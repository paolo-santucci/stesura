> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] Milestone 6: Continuous editor and owner check 1

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md  # path to LP-spec if this SP derives from a long-plan phase
milestone: 6    # milestone number from LP-plan, if applicable
```

**Date**: 2026-12-23
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: <name, YYYY-MM-DD> · <name, YYYY-MM-DD>
**Status**: archived
**Archived-date**: 2026-12-23
**Plan ref**: `docs/plans/sp-20261223-m6-continuous-editor-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section.
     Why does this work exist? What user or system problem does it solve?
     Be specific: who is affected, how often, what breaks or is missing.
     If parent_spec is set, ground this section in the parent's §1 and the
     relevant milestone's FRs — do not reinvent context. -->

### 1.1 Who is affected and what is missing

The owner is the first user tester (parent OQ-16) and, through the owner, every later author of Stesura. Today (main at 22d4aa8) none of them can write a multi-chapter book in the application. The live editor in `src/ui/editor_view.rs` is still the pre-M5 design: one single-chapter `GtkTextView` with native undo, an 800 ms autosave on the GTK main thread through `Library::save`, which refuses a book with more than one chapter (`MultiChapterUnsupported`), and a footer label with a Retry button for save failures. `Workspace` holds an `OpenedBook`, not an `EditingSession`. The M5 session (`crates/stesura-core/src/editing_session*`) already provides the contract the editor has to bind to: one chronological 50-action history for text and structure, `ChangeReport` and `HistoryStep`, `join_at_boundary`, an off-thread flush worker with `FlushState`, `poll`, `next_flush_deadline`, `flush_and_wait`, `reconcile`, `retry_recovery` and classified `StorageFailure` values. Nothing in the interface uses them yet except a smoke-only adapter (`projected_action.rs`). The M3 experiments settled that `GtkTextView` is kept (parent D-05): the chapter-sheet spike passed its criteria in CI against its own mirror, not against the session. The panes, banner, page-token stylesheet, header zones and keyboard actions of the design bible do not exist in the shell.

This work matters on every writing session: the author's text goes through this surface, so a divergence between the buffer and the model, a missing banner or a mis-bound Undo is a data-safety defect (vision D1, P2), and the surface is also where the north star (the author never loses their place, P1) is felt.

Parent grounding (`docs/specs/lp-20261217-stesura-1-0-spec.md` §1 and plan Milestone 6): this is Phase 6, the fan-out point for M7 to M11. It makes the whole book one continuous editable space with chapter sheets and ends in a release-profile bundle that the owner checks on real GNOME (owner check 1). The risks this milestone must retire are R-01 (a native edit removing a chapter separator), R-02 (typing latency on a long book), R-05 and R-16 (sheet drawing and canon elements on `GtkTextView`), R-12 (a storage error stranding unsaved prose) and R-14 (a debug-profile bundle distorting the checks).

### 1.2 What this milestone builds

1. The book as one continuous editable `GtkTextView` surface bound to `EditingSession`: typing, selection, cut, copy, paste, drag and drop, deletion and Undo/Redo across chapter boundaries, with native GTK undo off (FR-01 to FR-16).
2. Chapter sheets on the desk, chapter heads, empty and trailing chapters, book typography and a page-token stylesheet with a shared `PageTheme` (FR-17 to FR-28).
3. Chapter titles outside the buffer, and insert, reorder, split, merge and delete of chapters with Undo (FR-29 to FR-37).
4. The Enter gestures (paragraph, scene break, new chapter) and the core inline and paragraph formatting (FR-38 to FR-44).
5. The project window: header, BOOK and MARGIN panes, corner status, keyboard navigation, caret return after any excursion, and the periphery dimming (FR-45 to FR-59).
6. The save-failure experience: a persistent banner driven by `FlushState`, a working path to save, and a guarded close (FR-60 to FR-70).
7. The isolated test library, the release-profile bundle with install steps, the tests and gates that prove the above, and the owner-run checklist for owner check 1 (FR-71 to FR-82).

### 1.3 Scope boundary

| In scope | Out of scope (not built here) |
|----------|-------------------------------|
| Manuscript view of the whole book on `GtkTextView` over the M5 session | Notes, Outline and Darlings views and their pane contents (M7, M8); the view switcher appears only when a second view exists |
| Sheets, heads, scene breaks, empty chapters, body typography, Paper profile and system high contrast | Drop cap, typewriter scrolling, focus mode (canon-deferred); paginated Page views and a custom widget (M10) |
| Chapter title edit, insert, reorder, split, merge and delete with Undo | Placeholders, Ctrl+J, Darlings keeping deleted text (M7); spellcheck (M9); PDF preview and export (M11) |
| Enter gestures; bold, italic, underline, strike; flush and poetry paragraphs | Smart typography, alignment, font choice, page profile switch and preferences, persisted zoom (M13) |
| BOOK and MARGIN panes with chapter content only; corner status; dimming | Words today, goals and sprints, Find and Replace, snapshots, backups, onboarding, bookshelf redesign (M13) |
| Save-failure banner, retry, reconcile, copy-all and reopen, guarded close | Saving a copy to a file chosen through a portal (needs a new permission decision) |
| Isolated development library, release-profile bundle, install steps, smokes and gates | Merge to main, a stable release, a Flathub build and any Flatpak workflow dispatch (not authorized) |
| An owner-run checklist for owner check 1 | Performing owner check 1 (MC-03): it stays open after the build |

Non-goals follow from this boundary. The vision's non-goals are untouched: pasted rich content is flattened (NG4), nothing is sent over a network (NG2, NG5) and no text is generated (NG3).

### 1.4 Evidence limits

The spike Orca statements are the owner's report of local tests with no versions recorded, and IBus was never tested; neither is acceptance of this editor. Xvfb runs and the application smoke do not establish behaviour on real GNOME Wayland, Orca or IBus. Latency figures from the development host are recorded with their hardware and are not owner-hardware figures. The assessment is in `docs/specs/sp-20261223-m6-continuous-editor-assessment/consolidated-inputs.md` and its five module reports.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

Parent traceability: every row names the parent FR it decomposes (parent FR-12, FR-14 to FR-21, FR-30). Groups: session binding and editing FR-01 to FR-16; sheets, typography and tokens FR-17 to FR-28; titles and structure FR-29 to FR-37; Enter gestures FR-38 to FR-41; formatting FR-42 to FR-44; project window and keyboard FR-45 to FR-59; save-failure experience FR-60 to FR-70; library and test isolation FR-71 to FR-75; bundle, tests, owner checklist and docs FR-76 to FR-82. The M5 session API is the contract; where a requirement names an action label it is the English msgid and is translated.

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | Opening a book creates an EditingSession and fills one GtkTextView buffer with the manuscript projection of all its chapters, and the interface keeps only the book id, never an OpenedBook. (parent FR-14, FR-21) | Must |
| FR-02 | Native GTK undo is disabled on the manuscript buffer, and Undo and Redo run only through the session history from `win.undo` and `win.redo` actions bound to Ctrl+Z and Shift+Ctrl+Z. (parent FR-14 (D-07)) | Must |
| FR-03 | Each typed character or deletion-key press inside one chapter is sent to the session as a typing edit through `replace_projected`, so consecutive typing coalesces under the core grouping policy. (parent FR-14 (D-07)) | Must |
| FR-04 | A paste is sanitised (CRLF and lone CR become LF; NUL and U+FFFC are removed) and committed as one edit with source Paste. (parent FR-14) | Must |
| FR-05 | Cut, delete, typing over and paste over a selection that spans chapter boundaries replace exactly the selected text, keep every chapter boundary and title, and leave the buffer equal to the projection. (parent FR-14) | Must |
| FR-06 | Dragging selected text to another place in the book, in the same or another chapter, is one Undo step and leaves the buffer equal to the projection. (parent FR-14) | Must |
| FR-07 | Backspace at the start of an untitled chapter, or Delete at the end of the previous chapter, does not delete the virtual separator in the buffer and merges the two chapters through `join_at_boundary` as one Undo step. (parent FR-14, FR-17 (OQ-01)) | Must |
| FR-08 | When a boundary join is refused (titled chapter or marked section), the text, caret and history stay unchanged and a non-modal, translated, announced message tells the author why. (parent FR-14, FR-17 (OQ-01)) | Must |
| FR-09 | When the session refuses an edit, the buffer is restored from the session projection with the selection snapshot restored, and the author sees a translated notification. (parent FR-14, FR-12) | Must |
| FR-10 | IME composition stays out of the model until commit, and a commit reaches the session as one typing edit, including a commit over a cross-chapter selection. (parent FR-14, FR-16) | Must |
| FR-11 | Undo and Redo apply the session's returned change report to the buffer, then restore the caret and scroll the affected place into view, for at least 50 grouped actions of text and structure. (parent FR-14 (D-07)) | Must |
| FR-12 | The editor keeps the buffer equal to the session projection: debug builds compare full text after every applied edit, and release builds compare the span map and character count per edit with a full comparison at structural events, on window deactivation and before the closing flush. (parent FR-14 (R-01)) | Must |
| FR-13 | A single chapter registry keyed by chapter UUID owns each chapter's span, title overlay and sheet rectangle and is patched from each `ChangeReport` by a GTK-free `apply_report` function. (parent FR-14, FR-15 (R-05)) | Must |
| FR-14 | Every buffer write that does not come from a user action runs under an applying guard that stops session edits and dirty signals, and no `RefCell` borrow is held across a buffer mutation or storage call. (parent FR-14) | Must |
| FR-15 | After every edit, Undo, Redo, retry or reconcile, a main-loop timer follows `next_flush_deadline`, calls `poll`, maps the returned `FlushState`, and re-arms while a deadline exists. (parent FR-12 (parent FR-11 bound to the view)) | Must |
| FR-16 | The interface flushes on loss of window focus, on return to the library and on close, and calls the blocking `flush_and_wait` only at close, at return to the library and as the barrier before a structural command. (parent FR-12 (parent FR-11)) | Must |
| FR-17 | Each chapter is drawn on its own sheet on the desk with the page geometry tokens of bible §4.4 (`page.width` 720 px, `page.pad-x` 72 px, `page.pad-top` 70 px, `page.pad-bottom` 90 px, narrow-window rule below `page.width` plus 48 px). (parent FR-15 (D-04)) | Must |
| FR-18 | The sheet drawing stays aligned with the text during scroll, resize, zoom and editing, including an empty chapter and a trailing chapter, on a 150,000-word, 100-chapter book. (parent FR-15 (R-05)) | Must |
| FR-19 | Sheet, margin and title layout is driven by size, scroll and buffer-change events, and the editor registers no permanent tick callback. (parent FR-15 (R-05)) | Must |
| FR-20 | Each chapter title is shown as a chapter head overlay in the space above the first paragraph, outside the buffer text, using `type.chapter-head` (body font, 1.6 em, `page.ink-muted`, centred, 4 em above, 2 em below). (parent FR-15, FR-17 (bible §6.4)) | Must |
| FR-21 | An empty chapter shows its chapter head, then `page.pad-top`, one empty line and `page.pad-bottom`, with the caret on the empty line. (parent FR-15 (bible §6.4)) | Must |
| FR-22 | The first sheet starts with `page.pad-top`, and the 4 em above of the chapter head follows it, so the two add up. (parent FR-15 (bible §6.4)) | Must |
| FR-23 | The manuscript shows book typography from the first character: body size 17 px, line height 1.75, first-line indent 2 em, and no indent for the first paragraph of a chapter or scene and for flush paragraphs. (parent FR-18, FR-15) | Must |
| FR-24 | A scene break is shown as a centred glyph '⁂' in `page.ornament` with 1.5 em above and below. (parent FR-16, FR-18) | Must |
| FR-25 | All page tokens (desk, sheet, ink, muted ink, ornament, edge, geometry) come from one stylesheet scoped to `.page-surface` and one `PageTheme` module read by the drawing code, and no colour literal appears elsewhere. (parent FR-15, FR-18) | Must |
| FR-26 | With the system high-contrast setting on, the sheet is `#ffffff` with ink `#000000` and muted ink equal to ink, with a 1 px ink-colour sheet edge. (parent FR-15 (bible §4.5)) | Should |
| FR-27 | The author can zoom the page layer from 50 % to 200 % with Ctrl+plus, Ctrl+minus and Ctrl+0, and sheets, heads and margins scale together. (parent FR-15) | Must |
| FR-28 | Content the model cannot edit is shown as a focusable read-only inline block labelled 'Kept as in the file' with a dashed 1 px edge and is never altered by any edit. (parent FR-14, FR-18 (bible §6.4)) | Must |
| FR-29 | The author renames the current chapter with the 'Rename chapter' action (F2) in an inline entry popover anchored to the head, and the title is stored outside the body text and offsets. (parent FR-17 (TIT-01, TIT-03)) | Must |
| FR-30 | Each chapter head is exposed to the accessibility tree as a level-1 heading and is reachable by keyboard through the BOOK pane and the Rename action. (parent FR-17, FR-15 (NFR-04)) | Must |
| FR-31 | The author inserts a new chapter after the current one with the 'New chapter' row at the bottom of the BOOK list or a keyboard action, as one Undo step. (parent FR-17 (DOC-03)) | Must |
| FR-32 | The author moves the current chapter up or down with Shift+Ctrl+Up and Shift+Ctrl+Down or the 'Move up' and 'Move down' menu entries, as one Undo step. (parent FR-17 (DOC-05, TIT-06)) | Must |
| FR-33 | The author reorders chapters by dragging rows in the BOOK pane, with the same result as the keyboard move. (parent FR-17 (DOC-05)) | Should |
| FR-34 | The author splits the current chapter at the caret with a 'Split chapter here' action, creating an untitled chapter that begins at the caret, as one Undo step. (parent FR-17 (DOC-08)) | Must |
| FR-35 | The author merges the current chapter into the previous one with a 'Merge with previous' action, as one Undo step, and a refused merge keeps both chapters. (parent FR-17 (DOC-08, TIT-05)) | Must |
| FR-36 | The author deletes the current chapter with a 'Delete chapter' action that shows an `AdwToast` with Undo, as one Undo step, without a confirmation dialog. (parent FR-17 (DOC-03)) | Must |
| FR-37 | Every structural command runs after the originating signal emission, behind the flush barrier, as one history step, then updates the registry, BOOK pane, heads and sheets from its report and restores the caret. (parent FR-17) | Must |
| FR-38 | One Enter press in a paragraph creates a new paragraph at the caret. (parent FR-16 (DOC-02)) | Must |
| FR-39 | A second consecutive Enter on the empty paragraph just created turns it into a scene break. (parent FR-16 (DOC-02)) | Must |
| FR-40 | A third consecutive Enter turns the scene break into a new chapter that starts after it. (parent FR-16, FR-17 (DOC-02)) | Must |
| FR-41 | The Enter gesture count is reset by any other input and ignores keys pressed during IME composition. (parent FR-16) | Must |
| FR-42 | The author toggles bold, italic, underline and strike on the selection with Ctrl+B, Ctrl+I, Ctrl+U and an action for strike, and the formatting shows at once in book typography. (parent FR-18 (EDT-01)) | Must |
| FR-43 | The author sets the current paragraph as flush or as poetry with actions, and the typography follows `type.body.indent` (flush: 0) and `type.poetry.inset` (2.5 em each side, no indent). (parent FR-18 (EDT-03)) | Must |
| FR-44 | Each formatting change is one Undo step, is written to the book through the session and survives close and reopen. (parent FR-18, FR-14) | Must |
| FR-45 | The project window is an `AdwHeaderBar` over an `AdwOverlaySplitView` with the BOOK pane at the start, the manuscript in the content and the MARGIN pane at the end, with the header zones of bible §6.1 that exist in this milestone. (parent FR-19 (UX-01, UX-14)) | Must |
| FR-46 | The BOOK pane lists the chapters with title and word count in a `.navigation-sidebar` list, highlights the caret's chapter, follows structural changes, and moves the caret to a chapter when its row is activated. (parent FR-19 (UX-17, OUT-08 subset)) | Must |
| FR-47 | The MARGIN pane shows the caret's chapter title and word count, follows the caret, and contains no control for a feature that does not exist yet. (parent FR-19 (UX-17)) | Must |
| FR-48 | F9 toggles the BOOK pane, Shift+F9 toggles the MARGIN pane, and below the 720 sp narrow breakpoint the panes overlay the page. (parent FR-19 (UX-02, KEY-02)) | Must |
| FR-49 | F6 and Shift+F6 cycle the focus through page, corner status, BOOK, MARGIN and header bar, skipping closed panes. (parent FR-19 (KEY-02)) | Must |
| FR-50 | After any excursion to a pane, popover, menu or dialog, the caret, selection and scroll position return exactly to where they were. (parent FR-19 (NAT-04, UX-17, P1)) | Must |
| FR-51 | Ctrl+Page Up and Ctrl+Page Down move the caret to the start of the previous or next chapter and scroll it into view. (parent FR-19 (KEY-01)) | Must |
| FR-52 | Corner status shows the chapter and position at the bottom left and the total word count and save state at the bottom right, on the desk or in the open pane's footer, as a polite live region. (parent FR-19 (UX-16)) | Must |
| FR-53 | Chapter and total word counts update incrementally from change reports without scanning the whole book per keystroke. (parent FR-19 (OQ-20)) | Must |
| FR-54 | Ctrl+L opens a Go to popover that matches chapter titles as the author types and jumps to the chosen chapter. (parent FR-19 (UX-02)) | Should |
| FR-55 | After 1.5 s of typing the header bar, panes and corner status dim to `chrome.dimmed-opacity` 0.55 over `motion.dim` 400 ms, and any pointer motion, chrome focus or shortcut restores them at once. (parent FR-20 (UX-15)) | Should |
| FR-56 | Below 600 sp the corner status moves into the header subtitle and below 720 sp the panes overlay the page, through `adw::Breakpoint`. (parent FR-19 (UX-14)) | Should |
| FR-57 | Returning to a book from the library within one application run puts the caret and scroll back at the position held when the author left it. (parent FR-19 (NAT-04)) | Should |
| FR-58 | Every action delivered in this milestone is reachable by keyboard alone, appears in the shortcuts window, and has an automated keyboard test. (parent FR-30 (KEY-01..04)) | Must |
| FR-59 | Every accelerator this milestone claims is registered in `SHELL_ACCELERATORS` and a test rejects clashes with the text view's own bindings and with each other. (parent FR-30 (KEY-06)) | Must |
| FR-60 | When a flush fails, an `AdwBanner` at the top of the content area states that the text is not saved and stays until the failure is resolved. (parent FR-12 (UX-08, bible §6.8)) | Must |
| FR-61 | After a save failure the unsaved prose stays visible, editable and in memory, and further edits are accepted and recorded. (parent FR-12 (R-12)) | Must |
| FR-62 | Banner visibility is derived from `FlushState` on every poll, not from the return value of a single call. (parent FR-12) | Must |
| FR-63 | For a failure the session can retry, the banner action 'Try again' retries the save and the result updates the banner. (parent FR-12) | Must |
| FR-64 | For an external change, the banner offers 'Keep my text' and 'Load the file and reapply my edits', each calling `reconcile`, and neither runs automatically. (parent FR-12 (R-12)) | Must |
| FR-65 | When the session requires reopening, the banner offers 'Copy all text' and 'Reopen book', and Copy puts the whole manuscript on the clipboard. (parent FR-12 (R-12)) | Must |
| FR-66 | The banner's 'Show details' action opens a translated explanation of the failure class that contains no file path, OS error text or manuscript text. (parent FR-12 (UX-08)) | Must |
| FR-67 | After an external change or an unrecoverable failure no automatic retry runs until the author chooses an action. (parent FR-12 (M5D-08)) | Must |
| FR-68 | Closing the window or returning to the library with a failed or unsaved state keeps the window open and offers 'Cancel' (default) and 'Close without saving' in an `AdwAlertDialog`. (parent FR-12) | Must |
| FR-69 | The banner appears without moving keyboard focus out of the text, and is announced to the screen reader through a live region. (parent FR-12 (NAT-01, P5)) | Must |
| FR-70 | Every `StorageFailure`, `FlushState`, `SessionError`, `BoundaryRefusal` and `ChapterConflict` outcome has translated variant-only wording in a dedicated failure text module with no wildcard arm. (parent FR-12 (FR-02 core)) | Must |
| FR-71 | The author creates a new book from the bookshelf and it opens in the continuous editor with one empty chapter, and the author opens any listed book the same way. (parent FR-21 (UX-11)) | Must |
| FR-72 | The installed test build reads and writes only inside `<XDG data dir>/stesura-development/library`, never in any other directory. (parent FR-21 (NFR-09)) | Must |
| FR-73 | A validated create-only library directory option lets automated runs use a library outside the default location without touching real data. (parent FR-21) | Must |
| FR-74 | A deterministic generator writes the synthetic 150,000-word, 100-chapter fixture library with Unicode text, empty and trailing chapters, and is not part of the shipped build. (parent FR-21 (NFR-01)) | Must |
| FR-75 | The one-chapter refusal path, its smoke scenario `refuses_two_chapters` and its catalog message are removed. (parent FR-14) | Must |
| FR-76 | The Cargo workspace declares an explicit release profile and the Flatpak manifest builds and installs the release binary, with the pinned-command contract tests updated in the same change. (parent FR-21 (NFR-09, R-14)) | Must |
| FR-77 | Install steps for the release-profile bundle are written (download, user-only install, isolated library, synthetic fixture, uninstall) and state that the bundle is a test build, not a release. (parent FR-21 (NFR-09)) | Must |
| FR-78 | The application workflow runs a continuous-editor input-path smoke (keys, cut, paste, drag, delete, Undo, structure) and a save-failure smoke, and prints one golden line per scenario after its assertions. (parent FR-12, FR-14 (MC-01, MC-02)) | Must |
| FR-79 | The application workflow counts a floor of unit tests for the root crate and runs the keyboard-script unit tests, with a contract test pinning both. (parent NFR-07) | Should |
| FR-80 | Typing latency, edit-handler time, open time, closing-flush time and memory are measured on the release profile with the 150,000-word fixture and recorded with hardware, toolchain and inputs. (parent NFR-01 (MC-01)) | Must |
| FR-81 | An owner-run checklist for owner check 1 on real GNOME Wayland is delivered, covering writing, cross-chapter selection, scroll and resize, IME, Orca and keyboard-only use, with fields for session versions, and its result stays open after the build. (parent FR-12..FR-21 (MC-03)) | Must |
| FR-82 | The canon gaps found while building (hyphenation and justification, refused-merge notice, single-view switcher, drop cap) are recorded in the bible and the `DEVELOPMENT.md` M6 checkpoint with each decision. (parent FR-15 (R-16)) | Should |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

Parent NFR-01, NFR-03, NFR-04, NFR-05, NFR-06 and NFR-09 are decomposed here; parent NFR-02 (scalability) and NFR-07 (maintainability) are touched where stated. Bounded numbers marked [ASSUMED] are listed in section 8.

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Performance | Typing stays responsive on a long book (parent NFR-01). | p95 input-to-render below 50 ms and p95 edit-handler time (signal to session applied and spans updated) below 10 ms on the release profile with the 150,000-word, 100-chapter fixture, typing at start, middle and end; 0 disk operations and 0 `flush_and_wait` calls on the GTK main thread while typing; hardware, toolchain and flags recorded [ASSUMED thresholds]. |
| NFR-02 | Performance | Sheet drawing cost is bounded by the visible chapters, not the book. | p95 snapshot time for the sheet layer below 8 ms per frame at 100 chapters, and 0 permanent tick callbacks (grep over `src/` returns none) [ASSUMED]. |
| NFR-03 | Performance | The book opens and closes in a bounded time. | Time from open request to editable surface at most 5 s on the 150,000-word fixture; blocking closing flush at most 2 s at p95 with at most 20 s of unflushed typing; both measured and recorded [ASSUMED; budgets refined after first measurement as parent NFR-02 allows]. |
| NFR-04 | Performance | Memory stays bounded with a full history. | Resident memory with the fixture open and 50 history groups at most 500 MB, recorded with the measurement method [ASSUMED; the spike measured about 250 MB for the text view alone]. |
| NFR-05 | Reliability | No word is lost (parent NFR-03; vision P2, D1). | 0 text differences between buffer and session projection after every scenario of the input-path smoke (keys, cut, paste, drag, delete, IME commit, Undo, Redo, structure) in debug and release builds; 100 % of typed text present after an injected save failure; simulated crash recovers every flushed word; unflushed window at most 20 s. |
| NFR-06 | Reliability | Each storage failure class has a defined, tested path. | 100 % of `StorageFailure` classes, `FlushState` values and `SessionError` values covered by a banner-model unit test and a smoke or unit scenario; 0 automatic retries after `ExternalChange` or `Unrecoverable` within a 10-minute injected-clock window. |
| NFR-07 | Accessibility | Keyboard, screen reader, contrast and scaling (parent NFR-04; bible §8). | 100 % of the actions delivered here reachable by keyboard alone with an automated test; AT-SPI readback finds the text region and every chapter heading with vsync on; page text contrast at least 4.5:1 (Paper ink 16.3:1, muted 5.5:1); pointer targets at least 24 by 24 px and pane rows at least 34 px high; Orca, 200 % text scale and high contrast recorded in owner check 1 on real GNOME, not claimed from Xvfb. |
| NFR-08 | Flow | No modal interruption while writing (parent NFR-05; vision P5). | 0 dialogs, 0 focus changes and 0 toasts caused by autosave or non-critical events in a 5-minute typing smoke; a save-error banner appears with 0 change of keyboard focus; the Enter gestures need 1, 2 and 3 key presses for paragraph, scene break and chapter. |
| NFR-09 | Localization | Italian and English are first-class (parent NFR-06). | 0 hardcoded user-visible strings (`tests/test_catalogs.py` passes); every new msgid translated in the Italian catalog; Italian-locale smoke passes; plural forms use `ngettext`; the obsolete one-chapter msgid is removed from all catalogs. |
| NFR-10 | Maintainability | TDD, module ownership and complexity (parent NFR-07; AGENTS.md §2). | All AGENTS.md §5 gates green on the exact candidate commit; counted core test floor (873) not lowered; each new or changed source file at most 500 aggregate cyclomatic complexity; no GTK type in `stesura-core`; one new module per new responsibility; stale `#![allow(dead_code)]` in the session modules and `window.rs` removed. |
| NFR-11 | Reproducibility | The test bundle is the release profile, built offline from pinned sources (parent NFR-09; R-14). | The Flatpak workflow on the exact PR SHA builds with the release profile offline and passes the sandbox smoke; Flatpak permissions unchanged; no `--features` in the shipped build; the bundle is described as a test build, not a release. |
| NFR-12 | Security | The test build touches only its own data and leaks no internals. | All files written lie under the development library directory (trace-verified); 0 file paths, OS error strings or manuscript text in any user-visible failure message (variant-only wording tests). |
| NFR-13 | Compatibility | The widgets the canon needs exist in the runtime. | `AdwBanner`, `AdwOverlaySplitView`, `adw::Breakpoint`, `AdwAlertDialog` and `AdwShortcutsDialog` are present in the libadwaita of the GNOME 50 runtime and the native CI and container libraries, verified before use and recorded. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

Canon present: `docs/canon/ui-design-bible.md` is read (sections 4, 5, 6.1 to 6.4, 6.8, 7, 8, 9, 10). Component names below are the bible's (Project window, Corner status, Side panes, Manuscript page, Go to popover, Feedback) and Libadwaita's as shipped; tokens are the bible's IDs (`page.*`, `type.*`, `chrome.*`, `motion.*`, `breakpoint.*`). Architecture decisions of this milestone are numbered **M6D-nn** (parent decisions are D-nn and M5 decisions M5D-nn; neither is renumbered). The base is main 22d4aa8 in the worktree `../stesura-m6`; no other milestone branch is in flight (the branch list shows only documentation branches), so the rebase rule in 4.1.4 is a precaution.

### 4.0 Architecture decisions

| ID | Decision | Why (trade-off) | FRs |
|----|----------|-----------------|-----|
| M6D-01 | The interface binds to `EditingSession` only. A new GTK-side owner `BookEditor` (one per open book) holds the session in a `RefCell`, the chapter registry, the applying guard and handles to the page widgets. `Workspace` keeps the library, the page stack and `RefCell<Option<Rc<BookEditor>>>`; it never holds an `OpenedBook` again. | The session already owns the book and moves it to its flush worker (M5D-01); a second holder would be a second truth. A new owner instead of new `Workspace` fields answers the I6 god-struct finding. | FR-01, FR-14 |
| M6D-02 | Threading: every interface object, the session and its calls live on the GTK main thread. The only other thread is the session's own flush worker, which the interface never sees. There is no `Mutex` in the application crate. | `EditingSession` is designed for one caller; the off-thread part is internal. Message passing from the UI would duplicate the worker. | FR-14, FR-15 |
| M6D-03 | Borrow discipline: a function borrows the session, makes one call, moves the owned outcome (`EditOutcome`, `HistoryStep`, layouts) out, drops the borrow at the end of a visible block, and only then writes the buffer. No `Ref` or `RefMut` of the session or registry is alive while the buffer is mutated or storage is called. No helper returns a borrow (AGENTS.md 2.3, 2.4). | Buffer writes emit signals that re-enter the bridge; a live borrow there is the `BorrowMutError` of EC-22. | FR-14 |
| M6D-04 | Single-replacement edits go through `EditingSession::replace` with logical `Position`s resolved by the registry, not through `replace_projected`. Note for sp-qa and the owner: FR-03 names `replace_projected`; its outcome (one typing edit per key, core coalescing) is kept, only the entry point differs, because `replace_projected` re-projects and compares the whole book on every call (assessment C3, O(book) per keystroke against NFR-01). | `replace` is the position-addressed twin with the same grouping path (`record_edit`); the registry gives positions in O(log chapters). | FR-03, FR-05, NFR-01 |
| M6D-05 | The edit bridge decides every buffer signal before GTK applies it, with the session as judge (OQ-M6-29): an edit inside one chapter that the session applies passes through to GTK unchanged; a refused edit is stopped before GTK applies it (the buffer is never changed, so no rollback is needed); a deletion of exactly a separator is stopped and the join runs after the emission; a deletion across chapters is stopped and replayed as one deletion per chapter inside the handler under the applying guard (the spike's proven technique); a paste is session-first (M6D-07). | Prevent-before needs no rollback in the common cases and keeps GTK's iterators valid; the spike passed A-BOUNDARY with exactly this split. | FR-05, FR-07, FR-09, C1 |
| M6D-06 | A GTK user action (`begin-user-action` to `end-user-action`) with two or more session edits becomes exactly one history entry through a new core pair `begin_user_action` / `end_user_action`. A user action with one edit follows the grouping policy unchanged, so typing still coalesces. If any edit of an action is refused, later edits of the same action are stopped and the action is abandoned: the session reverts the edits recorded since `begin_user_action` and returns the report the view replays (the "rebuild and restore the selection snapshot" path of FR-09). `ProjectedGroup` is not used by the interface in this milestone (OQ-M6-30: no multi-replacement action exists here); `projected_action.rs` is removed. | Typing over a selection, an IME commit over a selection and a drag are two GTK edits; without folding they would be two Undo steps. A staged `ProjectedGroup` per action needs a whole-book projection per keystroke (C2, C3). | FR-04, FR-05, FR-06, FR-09, FR-10 |
| M6D-07 | Paste is session-first: `ManuscriptView::paste_clipboard` is overridden; it reads the clipboard text asynchronously, sanitises it (CRLF and lone CR to LF, NUL and U+FFFC removed), records one `replace` with `EditSource::Paste` over the selection and renders the report under the applying guard. Rich content is read as text only. Any other `insert-text` whose text needs sanitising (primary-selection paste, a drop) is stopped and replayed session-first after the emission with source Paste. | No stale-iterator case (the spike's paste bug) and one sanitising rule for every path. | FR-04, NG4 |
| M6D-08 | Chapter registry: one `ChapterRegistry` keyed by chapter UUID. Its span arithmetic is the core `SpanMap` (GTK-free, in `editing_session/span_map.rs`), patched per `ChapterChange` by `SpanMap::apply`; per-chapter view state (start mark, head label, last sheet rectangle, word count, title) is a value stored beside each span in the application crate. There is no index-keyed parallel vector (spike finding C2). | The span arithmetic has a second caller in M8 and M10 (outline, paginated view), so it belongs to the core (AGENTS.md 2.2, second-caller test); widgets stay in the application crate. Resolves OQ-M6-01. | FR-12, FR-13, FR-53 |
| M6D-09 | Structural reports (`structure_changed`) are applied by an ordered chapter diff from the core (`SpanMap::diff`: removed, inserted and moved chapters plus the text changes of the report), not by refilling the whole buffer. A full refill from the projection is the fallback when the post-apply consistency check fails, and the path used at open. | A rename or a move must not refill 150,000 words; a refill is correct but costs a visible freeze. | FR-11, FR-13, FR-37 |
| M6D-10 | Buffer equality (FR-12): debug builds compare the full buffer slice with `project().text` after every applied edit; release builds compare, per edit, the touched chapters' lengths (`Manuscript::chapter_len`) with the registry and the buffer's character count with the registry total, and run the full comparison at structural events, on window deactivation and before the closing flush. A mismatch refills the buffer from the session and shows a toast. Counters of full comparisons are kept in release builds for the smoke. | The full compare is O(book); the per-edit check is O(touched chapters). | FR-12, NFR-05 |
| M6D-11 | Formatting is a core edit (resolves OQ-M6-02: the M4 model already stores `Mark`, `ParagraphStyle::Flush` and `Block::Verse`; the session lacks only the commands). New `EditingSession::format` toggles a mark or sets a block look (Body, Flush, Poetry) over a range; poetry is a `Block::Verse` whose lines are the covered paragraphs. A format edit never changes the visible text, is memory-only, is its own closed history entry and is written by the next flush. Marks over or touching an unknown inline are refused. | Smallest change that keeps one model: the projection stays plain text and the view reads styling from a GTK-free layout (M6D-12). | FR-42 to FR-44 |
| M6D-12 | The view reads styling from a GTK-free `ChapterLayout` (`manuscript/layout.rs`): per chapter, its visible text, block ranges with kind (paragraph and style, stanza, scene break, unknown block), whether the block opens a section, mark runs, unknown-inline ranges and inline atoms. `format_tags.rs` maps it to `GtkTextTag`s whose metrics come from `PageTheme`. | The plain projection cannot carry styling; a second document copy in the view is forbidden (parent 5.1). | FR-23, FR-24, FR-28, FR-43 |
| M6D-13 | Atomic content is drawn with `GtkTextChildAnchor`s, one per U+FFFC of the projection, so buffer offsets stay equal to core offsets: scene break (a centred label '⁂' in `page.ornament` on a paragraph tagged `scene-break`), unknown block (a focusable read-only "Kept as in the file" widget with a dashed 1 px edge), placeholder (a read-only chip with its reminder in `mark.placeholder.*`, deletable as a whole; full placeholder work is M7) and anchor (an anchor with no widget). An unknown inline stays text with a non-editable `kept-inline` tag and its dashed edge drawn in the below-text layer. The equality check uses `get_slice` (anchors read as U+FFFC). | Inserting U+FFFC as text into `GtkTextBuffer` would be indistinguishable from an anchor; anchors also give focusable widgets for Orca. | FR-24, FR-28, NFR-07 |
| M6D-14 | The Enter gesture is a pure state machine (`enter_gesture.rs`) fed by a capture-phase key controller on the page: the first press lets GTK insert the line feed (normal typing path); the second, on the empty paragraph the first press made, calls `insert_scene_break`; the third calls `chapter_from_scene_break`, a composite of one history entry. Each press is its own Undo step (OQ-M6-07). Any other key, a caret move, an edit from another source, a pause beyond the grouping gap or an active preedit resets the count (OQ-M6-08). At the end of a stanza line the first press calls `end_stanza` (a stanza line can never be empty, so a line feed there would be refused). | The model has no "empty stanza line" and a scene break is atomic (U+FFFC, refused by `replace`), so presses two and three need core commands. | FR-38 to FR-41 |
| M6D-15 | Structural commands run from actions (never from inside a buffer signal); a structural request born inside a signal (boundary join) is queued with `glib::idle_add_local_once` and runs after the emission. Every structural call is preceded by the session's own barrier (`execute`, `join_at_boundary`, `run_composite` and structural Undo flush and wait). New chapter is `Split` at the end of the current chapter; merge with previous is `join_at_boundary` (typed refusals); delete shows an `AdwToast` with Undo that is dismissed by the next session change, so its Undo always reverts the delete. | No new core request is needed; the toast rule prevents its Undo from reverting later typing. | FR-07, FR-31 to FR-37 |
| M6D-16 | The flush pump (`flush_pump.rs`) is one `glib::timeout_add_local_once` armed at `next_flush_deadline` and re-armed after every state-changing session call and after each `poll`; it maps `FlushState` to the corner status and the banner. Window deactivation calls a new non-blocking `request_flush`. Close and library return first request a flush and wait for `Clean` through the pump for at most the 2 s budget (OQ-M6-06) while the page stays responsive, then call `close`, whose barrier returns at once on a clean session; a failure keeps the window open with the banner and the close guard. `flush_and_wait` is never called by interface code while typing. | The budget becomes enforceable without a blocking call; the session's barrier still guarantees durability. | FR-15, FR-16, FR-60, FR-68 |
| M6D-17 | Banner visibility is a pure function of `FlushState` (and `requires_reopen`) evaluated on every poll and after every session call (`BannerModel::from_state`); the presenter only applies the model. Actions: retryable failure, 'Try again' (`request_flush`); `ExternalChange`, 'Keep my text' and 'Load the file and reapply my edits' (`reconcile`); `Unrecoverable`, 'Copy all text' and 'Reopen book' (`retry_recovery`, then reopen); always 'Show details'. | FR-62's rule by construction; an unhandled state cannot show a stale banner. | FR-60 to FR-67 |
| M6D-18 | One page theme: `page_theme.rs` is the only file with page colour literals and token values (bible 4.1 to 4.5). It produces the `.page-surface` stylesheet text loaded once into one display-level `CssProvider`, and the `PageTheme` values the sheet drawing and tags read. Paper is the only selectable profile (OQ-M6-10); Night, Light and Brighter values are declared; system high contrast (`adw::StyleManager` `high-contrast`) and the dark-scheme desk rule are honoured. Zoom regenerates one zoom rule in the same provider. A test rejects colour literals in `src/` outside `page_theme.rs`. | Spike I6 and I7 (a provider per instance, literals in code); bible section 9 asks for one stylesheet and a shared struct. | FR-17, FR-25, FR-26, FR-27 |
| M6D-19 | Sheets are drawn in `snapshot_layer(BelowText)` of a `GtkTextView` subclass using the lifted `sheet_geometry.rs`; only the visible chapters are measured. Layout work is driven by the vertical adjustment, `notify::width`, zoom, the end of a buffer apply and style changes; each queues a draw and repositions the head overlays. There is no `add_tick_callback` anywhere in `src/`. The inter-sheet space hangs on the last paragraph of the earlier chapter (spike reading, also for an empty last chapter). | Spike C1: a permanent tick keeps the frame clock busy and hid the widget from AT-SPI. | FR-17 to FR-22, NFR-02 |
| M6D-20 | Window composition: `AdwHeaderBar` over two nested `AdwOverlaySplitView`s (outer: BOOK at the start; inner: MARGIN at the end, `sidebar-position` end), because one split view has one sidebar. The content is an overlay holding the `AdwBanner` at the top, the page scroller and the corner status. `adw::Breakpoint`s: below `breakpoint.narrow` (720 sp) both split views collapse; below `breakpoint.compact` (600 sp) the corner status moves into the header subtitle. The header centre shows the book title (single-view CANON GAP, OQ-M6-12). | Bible 6.1 anatomy with Libadwaita widgets as shipped. | FR-45, FR-48, FR-56 |
| M6D-21 | Shortcuts have one table, `accelerators.rs`: action, accelerators, scope (window, page capture, BOOK pane), label msgid and shortcuts-dialog section. `SHELL_ACCELERATORS` moves there. Session Undo and Redo, Ctrl+Page Up/Down are installed on a capture-phase `GtkShortcutController` of the page, so they win over the text view's own bindings (`text.undo`, horizontal page moves); the clash test accepts a text-view clash only for an entry marked as an intentional override. Shift+Ctrl+Up/Down are scoped to the BOOK pane, so the page keeps GTK's paragraph-selection keys. The shortcuts dialog is built from the same table. | One source for registration, clash test and help (KEY-06). | FR-02, FR-32, FR-58, FR-59 |
| M6D-22 | Test isolation: the installed build keeps `<XDG data dir>/stesura-development/library`; a new `--library-dir DIR` option runs the application on a library created at a path that must not exist yet (create-only, parent must exist, no symlink in the final component). The long-book fixture is written by a core example (`cargo run -p stesura-core --example long_book -- DIR`), uploaded by the application workflow as an artifact, and copied by the owner into the development library. The measurement mode `--measure-editor FIXTURE REPORT` exists only with the test-only `fixture` feature and works on a copy of the fixture. | One supported route per use (assessment I3); nothing test-only enters the shipped binary. | FR-72 to FR-74, FR-80 |
| M6D-23 | Release profile: an explicit `[profile.release]` (`opt-level = 3`, `debug = false`, `lto = "thin"`, `codegen-units = 1`, `panic = "unwind"`), the Flatpak manifest builds `cargo build --frozen --release` and installs `target/release/stesura`; the pinned strings in `tests/test_flatpak.py` and the gates in `tests/test_packaging.py` change in the same commit, each with a mutation test. The application workflow adds a release-profile smoke. | R-14; the pinned-command contract tests are the guard (assessment packaging-ci). | FR-76, NFR-11 |
| M6D-24 | Failure wording lives in a new `failure_text.rs` with one exhaustive `match` per type (`StorageFailure`, `FlushState`, `SessionError` with the inner `Error` via `error_text::message`, `BoundaryRefusal`, `ChapterConflict`, `Reconciled`) and no wildcard arm; texts carry no path, OS text or manuscript text. | Variant-only wording pattern of `error_text.rs`; a new type family is a new responsibility. | FR-66, FR-70, NFR-12 |

### 4.1 Components involved

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `stesura-core` `editing_session.rs` (facade) | Existing, extended | New `mod` and `pub use` lines only; stale `#![allow(dead_code)]` removed here and in `change_report.rs`, `grouping.rs` and the other session modules that the interface now reaches (NFR-10). |
| `editing_session/span_map.rs` | New (core) | `SpanMap`: chapter spans keyed by UUID, `apply(&ChangeReport)`, `diff` for structural reports, offset and position conversion in O(log n) (M6D-08, M6D-09). |
| `editing_session/user_action.rs` + `history.rs` | New + existing | `begin_user_action` / `end_user_action`; the history gains a mark-and-fold operation (M6D-06). |
| `editing_session/formatting.rs` | New (core) | `format`, `insert_scene_break`, `end_stanza`, `chapter_from_scene_break` (M6D-11, M6D-14). |
| `document/format.rs` | New (core) | `ChapterDocument` operations behind formatting: toggle a mark with canonical renesting, set a block look, scene break and stanza end; validated by the model constructors. |
| `flush_schedule.rs` + `flush_worker.rs` | Existing, extended | `request_flush` (non-blocking "due now") for focus loss, close and 'Try again' (M6D-16). |
| `manuscript/layout.rs` + `manuscript/words.rs` | New (core) | `ChapterLayout` for the view (M6D-12); `count_words` per parent OQ-20; `Manuscript::chapter_len` and `chapter_layout`. |
| `crates/stesura-core/examples/long_book.rs` | New (core example, not shipped) | Deterministic 150,000-word, 100-chapter fixture writer through the public `Library` API (FR-74). |
| `src/ui/book_editor.rs` | New | `BookEditor`: per-book owner of the session, registry, applying guard and consistency counters; open and close of a book (M6D-01 to M6D-03). |
| `src/ui/chapter_registry.rs` | New | `ChapterRegistry`: `SpanMap` plus per-chapter view state keyed by UUID (FR-13). |
| `src/ui/buffer_render.rs` | New | Fills and patches the buffer from layouts and reports under the applying guard: text, child anchors, tags, caret and reveal (FR-11, FR-12). |
| `src/ui/format_tags.rs` | New | Tag table of the Manuscript page: marks, body indent, flush, poetry inset, first-of-section, scene break, kept-inline, chapter gap; metrics from `PageTheme` (FR-23, FR-24, FR-43). |
| `src/ui/edit_bridge.rs` | New | Buffer signals to session calls (M6D-05 to M6D-07), paste sanitising, boundary key routing. |
| `src/ui/enter_gesture.rs` | New (pure) | Enter press state machine (M6D-14). |
| `src/ui/manuscript_view.rs` | New (replaces `editor_view.rs`) | `ManuscriptView`, the `GtkTextView` subclass of the Manuscript page: desk and sheets below text, paste override, zoom, capture key controller, `.page-surface` (FR-17 to FR-19, FR-27). |
| `src/ui/sheet_geometry.rs` | New (copied from `spikes/chapter-sheets/src/sheet_geometry.rs` with its tests) | Pure sheet rectangle maths; tokens come from `PageTheme`, not from constants (FR-17, FR-22). |
| `src/ui/chapter_heads.rs` | New | Chapter head overlays (`type.chapter-head`), heading role level 1, event-driven positioning (FR-20, FR-30). |
| `src/ui/rename_popover.rs` | New | 'Rename chapter' inline entry popover anchored to the head (FR-29). |
| `src/ui/page_theme.rs` | New | `PageTheme` and the single `.page-surface` stylesheet (M6D-18). |
| `src/ui/project_window.rs` | New | Project window composition: header zones, nested `AdwOverlaySplitView`s, content overlay, breakpoints (M6D-20). |
| `src/ui/book_pane.rs` / `src/ui/margin_pane.rs` | New | Side panes BOOK (`.navigation-sidebar` list, 'New chapter' row, drag and menu reorder) and MARGIN (caret's chapter title and words) (FR-46, FR-47, FR-31 to FR-33). |
| `src/ui/corner_status.rs` | New | Corner status: chapter and position, total words and save state; desk or pane footer placement; compact subtitle; polite live region (FR-52, FR-56). |
| `src/ui/chrome_dimming.rs` | New | Dimmed periphery after 1.5 s of typing (FR-55). |
| `src/ui/caret_memory.rs` | New (takes `SelectionSnapshot` from `projected_action.rs`) | Caret, selection and scroll snapshot and restore for excursions and library return (FR-50, FR-57). |
| `src/ui/edit_actions.rs` | New | `win.undo`, `win.redo`, mark toggles, flush, poetry, body (FR-02, FR-11, FR-42 to FR-44). |
| `src/ui/chapter_actions.rs` | New | Rename, new, move up and down, split, merge with previous, delete with toast (FR-29, FR-31 to FR-37). |
| `src/ui/navigation_actions.rs` + `src/ui/go_to.rs` | New | Pane toggles, F6 cycle, chapter jumps, zoom, Go to popover (FR-48, FR-49, FR-51, FR-54, FR-27). |
| `src/ui/accelerators.rs` + `src/ui/shortcuts_dialog.rs` | New | Shortcut table and clash test (M6D-21); `AdwShortcutsDialog` from the table (FR-58, FR-59). |
| `src/ui/flush_pump.rs` | New | Deadline timer, poll, focus-loss flush, close wait (M6D-16). |
| `src/ui/save_banner.rs` | New | `BannerModel` (pure) and the `AdwBanner` presenter, banner actions, details dialog (M6D-17). |
| `src/ui/close_guard.rs` | New | Close and library-return guard: pure decision plus `AdwAlertDialog` 'Cancel' / 'Close without saving' (FR-68). |
| `src/ui/failure_text.rs` | New | Variant-only wording for session outcomes (M6D-24). |
| `src/ui/window.rs` | Existing, rewritten | Application start, `--library-dir` root, library and project pages in the stack, close request through the close guard; `Workspace` reduced (M6D-01). |
| `src/ui/library_view.rs` | Existing, changed | `create_book` and `open_book` open a `BookEditor` (recovery before any session stays as is) (FR-71). |
| `src/ui/editor_view.rs`, `src/ui/projected_action.rs`, `src/ui/smoke/projected_group.rs` | Existing, removed | Superseded by the components above; the single-chapter save path and its `MultiChapterUnsupported` path disappear from the interface (FR-75). |
| `src/ui/smoke.rs`, `smoke/failure.rs`, `smoke/recovery.rs`, `smoke/keyboard.rs` | Existing, changed | `refuses_two_chapters` removed; the smoke drives the new editor through real buffer signals; new report vocabulary for the keyboard smoke (FR-75, FR-78). |
| `src/ui/smoke/continuous_editor.rs`, `smoke/save_failure.rs` | New | Input-path smoke and save-failure smoke, one golden line per scenario (FR-78). |
| `src/ui/measure.rs` (feature `fixture`) | New | `--measure-editor` harness for NFR-01 to NFR-04 (FR-80). |
| `src/main.rs` | Existing, changed | `--library-dir` and (with `fixture`) `--measure-editor`; usage text. |
| `src/ui/style.rs` | Existing, reduced | Chrome-only CSS (layout properties and Libadwaita variables); the serif rule moves to `page_theme.rs`. |
| `src/ui/error_text.rs` | Existing | Reused for the inner `stesura_core::Error` of `SessionError::Rejected`; the `MultiChapterUnsupported` text is removed only if the variant stops being reachable from the interface (the core variant itself stays). |
| `Cargo.toml`, `flatpak/io.github.paolo_santucci.Stesura.json`, `tests/test_flatpak.py`, `tests/test_packaging.py` | Existing, paired edits | Release profile and release install (M6D-23). |
| `.github/workflows/application.yml` | Existing, changed | Release-profile smoke, root-crate test floor, keyboard-script unit tests, fixture artifact upload; path filter unchanged (all new paths are under `src/`, `crates/`, `tests/`). |
| `tests/golden/smoke-en.txt`, `smoke-en-fixture.txt`, `tests/keyboard_smoke.py` | Existing, changed | New golden lines; keyboard steps for every new action within the 60 s budget. |
| `po/stesura.pot`, `po/it.po`, `po/en.po` | Existing, changed | New msgids translated; the one-chapter msgid removed (NFR-09). |
| `README.md`, `docs/testing/install-test-build.md`, `docs/testing/owner-check-1.md`, `DEVELOPMENT.md`, `docs/canon/ui-design-bible.md` | Existing + new | Install steps (FR-77), owner checklist (FR-81), M6 checkpoint and canon-gap records (FR-82). |

#### 4.1.1 Module dependency rules

- `stesura-core` gains no dependency and no GTK type. `span_map`, `layout` and `words` depend only on `manuscript` and `editing_session` types; `document/format.rs` depends only on the document model and the edit helpers of `document/edit.rs` (made `pub(super)` where the flatten and rebuild items are reused, no copy).
- In the application crate the pure modules (`enter_gesture`, `sheet_geometry`, the model halves of `save_banner`, `close_guard`, `corner_status` and `failure_text`) import no `gtk` item in their tested functions, so their unit tests run without a display.
- Feature modules never call each other: `BookEditor` is the composition point for one book and `project_window` for the widgets. A pane, the banner or the status learns of a change through a call from `BookEditor` (`refresh(&Snapshot)`), never by reading another module's widgets.
- Every closure captures `Weak<BookEditor>` or `Weak<Workspace>` (existing pattern); none holds a strong cycle.

#### 4.1.2 File scopes for parallel waves

Each group below owns its files exclusively; registration lines (`mod`, `pub use`, `src/ui.rs` `mod` list, `po/` catalogs, golden files) are owned by one scaffold task at the start of the build (empty module files plus all `mod` lines in one commit) and by one catalog-and-golden task at the end, so no two parallel tasks edit the same file.

| Group | Files (exclusive) | Depends on |
|-------|-------------------|------------|
| G0 scaffold | `editing_session.rs`, `manuscript.rs`, `document.rs`, `src/ui.rs` (`mod` lines), empty new files | none |
| G1 core spans | `editing_session/span_map.rs` | G0 |
| G2 core layout and words | `manuscript/layout.rs`, `manuscript/words.rs` | G0 |
| G3 core formatting | `document/format.rs`, `document/edit.rs` (visibility of helpers only), `editing_session/formatting.rs` | G0, G2 (layout types for tests) |
| G4 core user action and flush request | `editing_session/user_action.rs`, `editing_session/history.rs`, `editing_session/flush_schedule.rs`, `editing_session/flush_worker.rs`, removal of `#![allow(dead_code)]` in `change_report.rs` and `grouping.rs` | G0 |
| G5 fixture | `crates/stesura-core/examples/long_book.rs`, `crates/stesura-core/Cargo.toml` (example entry) | G0 |
| G6 packaging | `Cargo.toml` (profile), `flatpak/*.json`, `tests/test_flatpak.py`, `data/install.sh` only if needed | none |
| G7 pure UI | `enter_gesture.rs`, `sheet_geometry.rs`, `page_theme.rs`, `failure_text.rs`, `accelerators.rs` | G0 |
| G8 page | `manuscript_view.rs`, `chapter_heads.rs`, `rename_popover.rs`, `style.rs` | G7 |
| G9 buffer | `chapter_registry.rs`, `buffer_render.rs`, `format_tags.rs` | G1, G2, G7 |
| G10 bridge | `edit_bridge.rs` | G4, G9 |
| G11 save path | `flush_pump.rs`, `save_banner.rs`, `close_guard.rs` | G4, G7 |
| G12 chrome | `project_window.rs`, `book_pane.rs`, `margin_pane.rs`, `corner_status.rs`, `chrome_dimming.rs` | G7 |
| G13 actions | `edit_actions.rs`, `chapter_actions.rs`, `navigation_actions.rs`, `go_to.rs`, `caret_memory.rs`, `shortcuts_dialog.rs` | G3, G7 |
| G14 integration | `book_editor.rs`, `window.rs`, `library_view.rs`, `main.rs`, removal of `editor_view.rs` and `projected_action.rs` | G8 to G13 |
| G15 smokes and CI | `src/ui/smoke*`, `src/ui/measure.rs`, `tests/keyboard_smoke.py`, `tests/test_packaging.py`, `.github/workflows/application.yml` | G14 |
| G16 catalogs, golden, docs | `po/*`, `tests/golden/*`, `README.md`, `docs/testing/*`, `DEVELOPMENT.md`, `docs/canon/ui-design-bible.md` | G15 |

`tests/test_packaging.py` is touched by G6 (manifest gates) and G15 (workflow gates): G6 owns it in its wave and G15 later; they are never parallel.

#### 4.1.3 Complexity budget

No new file is expected to approach 500 aggregate cyclomatic complexity; the largest risk is `edit_bridge.rs` (signal classification) and `buffer_render.rs`. If either exceeds about 300 during implementation, split by responsibility (for example `edit_bridge/cross_chapter.rs`), not by line count. `editing_session.rs` (666 lines) receives only registration lines.

#### 4.1.4 Rebase rule

Whoever merges second rebases; structural moves (removal of `editor_view.rs`, move of `SelectionSnapshot`, move of `SHELL_ACCELERATORS`) are pure-move commits; `failure_text.rs` and `error_text.rs` matches cover the variants of the merge base.

### 4.2 Component interactions

Component view (arrows are calls; the session is the only path to storage):

```mermaid
flowchart LR
    subgraph main ["GTK main thread"]
        KV[ManuscriptView key controller] --> EG[enter_gesture]
        TB[GtkTextBuffer signals] --> EB[edit_bridge]
        ACT[edit, chapter and navigation actions] --> BE[BookEditor]
        EB --> BE
        EG --> BE
        BE --> SES[EditingSession]
        BE --> REG[ChapterRegistry and SpanMap]
        BE --> BR[buffer_render]
        BR --> TB
        BR --> FT[format_tags and PageTheme]
        BE --> FP[flush_pump]
        FP --> SES
        FP --> SB[save_banner]
        FP --> CS[corner_status]
        BE --> PANES[book_pane and margin_pane]
        BE --> HEADS[chapter_heads]
    end
    SES -. owns and moves the book .-> FW[flush worker thread]
    FW --> LIB[Library journal and files]
```

Typing inside one chapter (hot path, pass-through):

```mermaid
sequenceDiagram
    participant GTK as GtkTextView and Buffer
    participant EB as edit_bridge
    participant REG as ChapterRegistry
    participant S as EditingSession
    participant BR as buffer_render
    participant FP as flush_pump
    GTK->>EB: begin-user-action
    EB->>S: begin_user_action()
    GTK->>EB: insert-text at offset, text
    EB->>REG: position_of(offset)
    REG-->>EB: Position in chapter
    EB->>S: replace(TextEdit, source Typing)
    S-->>EB: Applied with caret and report
    Note over EB,GTK: borrow dropped, emission not stopped
    GTK->>GTK: default handler inserts the text
    GTK->>EB: insert-text after handler
    EB->>REG: apply(report)
    EB->>BR: retag touched paragraphs
    GTK->>EB: end-user-action
    EB->>S: end_user_action(Commit)
    EB->>FP: rearm()
    FP->>S: next_flush_deadline()
```

Deletion across chapters and Backspace at a chapter start:

```mermaid
sequenceDiagram
    participant GTK as GtkTextBuffer
    participant EB as edit_bridge
    participant S as EditingSession
    participant BR as buffer_render
    GTK->>EB: delete-range from chapter 1 to chapter 3
    EB->>S: replace(start, end, empty)
    S-->>EB: Applied with three chapter changes
    EB->>GTK: stop_signal_emission_by_name delete-range
    EB->>BR: apply per-chapter deletions under applying guard
    BR->>GTK: delete chapter 3 head, chapter 2 body, chapter 1 tail
    Note over GTK,EB: nested signals see the guard and return at once
    GTK->>EB: delete-range of exactly one separator
    EB->>S: replace(separator range, empty)
    S-->>EB: BoundaryKey
    EB->>GTK: stop emission, buffer unchanged
    EB->>EB: idle_add_local_once join
    EB->>S: join_at_boundary(key) after the emission
    alt joined
        S-->>EB: Joined with HistoryStep
        EB->>BR: apply structural report and caret
    else refused
        S-->>EB: Refused with reason
        EB->>EB: toast and announce the refusal wording
    end
```

Undo of a structural entry, and the flush barrier:

```mermaid
sequenceDiagram
    participant U as Author
    participant A as edit_actions
    participant S as EditingSession
    participant W as flush worker
    participant BR as buffer_render
    participant SB as save_banner
    U->>A: Ctrl+Z on page capture controller
    A->>S: undo()
    S->>W: barrier flush and wait
    alt barrier and write succeed
        W-->>S: Clean
        S-->>A: Some HistoryStep with structure_changed
        A->>BR: apply diff and text changes, restore caret, reveal place
    else storage failure
        W-->>S: StorageFailure
        S-->>A: SessionError Storage
        A->>SB: refresh from flush_state
        Note over A,BR: buffer and history unchanged
    end
```

Flush pump, save failure and close:

```mermaid
sequenceDiagram
    participant FP as flush_pump
    participant S as EditingSession
    participant SB as save_banner
    participant CS as corner_status
    participant CG as close_guard
    FP->>S: poll() at the deadline
    S-->>FP: FlushState
    FP->>CS: show Saving, Saved or Not saved
    FP->>SB: BannerModel from state
    alt Failed ExternalChange or Unrecoverable
        SB-->>FP: banner with explicit actions, no deadline armed
    else retryable failure
        FP->>FP: rearm at the retry deadline
    end
    CG->>S: request_flush() on close request
    CG->>FP: wait for Clean up to 2 s
    alt Clean
        CG->>S: close()
        S-->>CG: Ok
        CG->>CG: destroy the window or show the library
    else failed or still dirty
        CG->>CG: keep window, AdwAlertDialog Cancel or Close without saving
    end
```

### 4.3 Data flow

1. **Open.** The library view runs recovery as today (a pending intent blocks opening until `recover_pending`), then `BookEditor::open(library.clone(), id)` calls `EditingSession::open`. The registry is built from `session.manuscript()` (`SpanMap::from_manuscript` and one `ChapterLayout` per chapter, collected under one borrow and moved out). `buffer_render::fill` writes the buffer once with tags and anchors under the applying guard, then the head overlays, the panes and the corner status are refreshed and the caret goes to the start of the book (or to the remembered position of FR-57).
2. **Edit.** A buffer signal reaches `edit_bridge`, which maps buffer offsets to positions through the registry and calls the session once. The outcome decides pass-through, stop, nested per-chapter apply, deferred join, or abandon (M6D-05, M6D-06). The registry is patched from the report, touched paragraphs are retagged from fresh layouts, word counts of touched chapters are recomputed on one coalesced idle callback (FR-53), and the pump is re-armed.
3. **Session-driven change** (Undo, Redo, format, Enter presses two and three, structural commands, reconcile, abandon). The caller receives a `HistoryStep`, an `EditOutcome` or a report; `buffer_render::apply` collects the needed layouts under a short borrow, drops it, then patches the buffer per chapter change (or per structural diff), restores the caret and scrolls `place` into view. The release consistency check runs (M6D-10).
4. **Persistence.** Only the session writes. The pump calls `poll` at each deadline; the worker writes off-thread; `FlushState` drives the corner status ('Saving', 'Saved', 'Not saved') and the banner. Focus loss calls `request_flush`.
5. **Failure.** A failed flush leaves prose, history and buffer untouched; the banner model is derived from the state; retryable failures retry on the session's schedule; `ExternalChange` and `Unrecoverable` wait for an action (`reconcile`, `retry_recovery`, Copy all text, Reopen book). After `reconcile` the history is empty and the buffer is refilled from the session.
6. **Close or library return.** The close guard requests a flush, waits up to 2 s through the pump, then calls `close`; on failure the window stays with the banner and the dialog. On success the `BookEditor` is dropped (the session's `Drop` joins the worker) and only the book id and the caret memory remain in `Workspace`.

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

There is no network API. The contracts of this milestone are Rust interfaces (public in `stesura-core`, `pub(super)` in the application crate), the command line, the GAction and shortcut table, the smoke report lines and the packaging strings. Every public core item gets Rustdoc with `# Errors` (and `# Panics` where one exists). Offsets are Unicode scalar values throughout.

### 5.1 New or changed API endpoints

#### 5.1.1 Core: spans (`editing_session/span_map.rs`, re-exported from `editing_session`)

```rust
/// Chapter spans of the projection, keyed by chapter UUID, in book order.
/// One virtual separator (one scalar) lies between adjacent spans.
pub struct SpanMap { /* ordered ids, lengths, prefix starts; index by id */ }

/// One step of a structural diff, in the order the view must apply it.
pub enum SpanStep {
    Remove { chapter: Uuid },                 // with the separator before it (after it for the first chapter)
    Insert { chapter: Uuid, index: usize, len: usize },
    Text(ChapterChange),                      // a text change inside a chapter that exists after the step
}

impl SpanMap {
    pub fn from_manuscript(manuscript: &Manuscript) -> Self;      // O(chapters + text length once)
    pub fn len(&self) -> usize;                                    // total scalars, separators included
    pub fn chapters(&self) -> impl Iterator<Item = (Uuid, Range<usize>)> + '_;
    pub fn span(&self, chapter: Uuid) -> Option<Range<usize>>;
    pub fn position(&self, offset: usize) -> Result<Position>;     // same tie-break as Projection::position
    pub fn offset(&self, position: Position) -> Result<usize>;
    pub fn apply(&mut self, report: &ChangeReport) -> Result<()>; // text reports only
    pub fn diff(&self, after: &Manuscript, report: &ChangeReport) -> Result<Vec<SpanStep>>;
}
```

Errors: `position` and `offset`, `Error::InvalidLocation` past the end or for an unknown chapter. `apply`: `Error::InvalidLocation` when a change names an unknown chapter or a range past the chapter's length; `Error::InvalidStructuralEdit` when the report has `structure_changed == true` (the caller must use `diff`). On error the map is unchanged. `diff`: `Error::InvalidStructuralEdit` when the steps cannot turn the current ids into the ids of `after` (the caller then refills). Invariant tested: after `apply` or the steps of `diff`, the map equals `SpanMap::from_manuscript(after)`.

#### 5.1.2 Core: layout and words (`manuscript/layout.rs`, `manuscript/words.rs`)

```rust
pub use crate::document::model::{Mark, ParagraphStyle};  // made nameable for the view

pub struct ChapterLayout {
    pub chapter: Uuid,
    pub title: Option<String>,
    pub text: String,              // the chapter's visible text, equal to its projection span
    pub blocks: Vec<BlockLayout>,  // in order, covering the text except the separators between blocks
    pub marks: Vec<MarkRun>,       // maximal runs with the same mark set, in order
    pub kept_inlines: Vec<Range<usize>>,   // unknown inlines (read-only text)
    pub atoms: Vec<InlineAtom>,    // placeholders and anchors, one scalar each
}
pub struct BlockLayout { pub range: Range<usize>, pub kind: BlockKind, pub opens_section: bool }
pub enum BlockKind { Paragraph(ParagraphStyle), StanzaLine { first: bool, last: bool }, SceneBreak, Kept }
pub struct MarkRun { pub range: Range<usize>, pub marks: MarkSet }
pub struct MarkSet { /* bit set over Mark */ }
pub enum InlineAtom { Placeholder { at: usize, reminder: String }, Anchor { at: usize } }

impl Manuscript {
    pub fn chapter_layout(&self, chapter: Uuid) -> Result<ChapterLayout>;  // O(chapter)
    pub fn chapter_len(&self, chapter: Uuid) -> Result<usize>;            // O(chapter)
}

/// Words of body text per parent OQ-20: maximal runs of letters, digits and joining
/// marks; an apostrophe between letters ends a word (l'amico = 2); U+FFFC counts as none.
pub fn count_words(text: &str) -> usize;
```

Errors: `Error::InvalidLocation` for an unknown chapter. `opens_section` is true for the first text block of a chapter and for the first text block after a scene break (FR-23). A stanza is reported per line (`StanzaLine`) so the view can tag each line with the poetry inset. No new dependency: `count_words` uses `char` classification from the standard library.

#### 5.1.3 Core: user actions (`editing_session/user_action.rs`)

```rust
pub enum UserActionEnd { Commit, Abandon }

impl EditingSession {
    /// Marks the start of one user action. Nested calls are counted; only the
    /// outermost pair folds. Does not close the open group.
    pub fn begin_user_action(&mut self);
    /// Commit: when two or more edits were recorded since the outermost begin, they
    /// become exactly one closed history entry (before = text at begin, after = live,
    /// changes in order); with one edit nothing changes. Abandon: the live text and the
    /// history return to their state at begin; the report undoes what was recorded.
    pub fn end_user_action(&mut self, end: UserActionEnd) -> Result<Option<ChangeReport>>;
}
```

Errors: `Error::InvalidStructuralEdit` for an `end_user_action` without a matching begin (nothing changes); a structural call between begin and end closes the action first (the fold never contains a structural step). `Commit` returns `Ok(None)`; `Abandon` returns `Ok(Some(report))`, or `Ok(None)` when nothing was recorded. Abandon keeps a pending redo only when nothing was recorded.

#### 5.1.4 Core: formatting, scene breaks and stanza end (`editing_session/formatting.rs`, `document/format.rs`)

```rust
pub enum BlockLook { Body, Flush, Poetry }

pub enum FormatRequest {
    /// On when any typed scalar in the range lacks the mark, off otherwise.
    ToggleMark { start: Position, end: Position, mark: Mark },
    /// Every text block the range touches takes the look. Poetry joins the touched
    /// paragraphs and stanzas of one chapter into one stanza, one line per paragraph;
    /// Body and Flush turn every touched stanza line into a paragraph of that style.
    SetLook { start: Position, end: Position, look: BlockLook },
}

impl EditingSession {
    pub fn format(&mut self, request: FormatRequest) -> Result<EditOutcome>;
    /// Turns the empty text paragraph at the position into a scene break followed
    /// by an empty body paragraph; the caret goes into that paragraph.
    pub fn insert_scene_break(&mut self, at: Position) -> Result<EditOutcome>;
    /// At the end of a stanza line: the stanza ends after that line, an empty body
    /// paragraph follows, and the later lines (if any) form a stanza after it.
    pub fn end_stanza(&mut self, at: Position) -> Result<EditOutcome>;
    /// The position is the empty paragraph right after a scene break: removes the
    /// break and splits the chapter so that a new untitled chapter starts with that
    /// paragraph. One history entry (a composite behind the barrier).
    pub fn chapter_from_scene_break(&mut self, at: Position)
        -> std::result::Result<Option<HistoryStep>, SessionError>;
}
```

Contract: `format` never changes the visible text; its report lists each touched chapter with `old.len() == new_len` over the restyled range. Each successful call is one closed history entry (the open group is closed before and after), memory only, and marks the chapter for the next flush. `insert_scene_break` reports `old: at..at, new_len: 2` (the break's U+FFFC and a separator); `end_stanza` reports `new_len: 1`. Mark nesting is rebuilt canonically: maximal runs, the longer run outside, ties ordered Strong, Emphasis, Underline, Strike, so the model rule "Strong around Emphasis" holds; the result is validated by `Paragraph::new` and `Verse::new`.

Errors (nothing changes on error): `Error::InvalidLocation` for an unknown chapter, an offset past the end, a reversed range, `insert_scene_break` not on an empty text paragraph, `end_stanza` not at a stanza line end; `Error::ProtectedContent` for a mark range that covers, starts or ends inside an unknown inline or crosses a span boundary without a valid model, for any range covering an unknown block, and for Poetry over an empty paragraph or one whose first character is a space or tab (a stanza line is never empty and never starts with a space, MR-03); `Ok(EditOutcome::Unchanged)` for an empty mark range or a look already in place. `chapter_from_scene_break`: `SessionError::Rejected(Error::InvalidLocation)` when the position is not right after a scene break; `SessionError::Storage` when the barrier or a write fails (memory and history as before).

#### 5.1.5 Core: flush request (`flush_schedule.rs`, `flush_worker.rs`)

```rust
impl EditingSession {
    /// Makes a pending flush due now and starts it when no job is in flight; never
    /// blocks. A clean session, a suspended schedule (ExternalChange, Unrecoverable)
    /// or a job in flight leave the state as it is. Returns the state, as poll does.
    pub fn request_flush(&mut self) -> &FlushState;
}
```

No error channel: a failure arrives in the returned or a later polled `FlushState`. It never retries after `ExternalChange` or `Unrecoverable` (M5D-08, FR-67).

#### 5.1.6 Core: unchanged contracts the view relies on

`open`, `replace`, `undo`, `redo`, `can_undo`, `can_redo`, `close_group`, `join_at_boundary`, `execute` (`Rename`, `Reorder`, `Delete`, `Split`), `poll`, `next_flush_deadline`, `flush_state`, `requires_reopen`, `reconcile`, `retry_recovery`, `close`, `manuscript`, `manifest`. `replace_projected`, `replace_projected_batch` and `ProjectedGroup` stay public and unused by the interface. The ignored `source` argument of `commit_projected_group` is not changed here.

#### 5.1.7 Application: book owner, registry and rendering

```rust
// book_editor.rs
pub(super) struct BookEditor {
    pub(super) id: Uuid,
    session: RefCell<EditingSession>,
    registry: RefCell<ChapterRegistry>,
    applying: Cell<bool>,                 // true while buffer_render writes
    stats: ConsistencyStats,              // Cell counters: full compares, refills, dropped edits
    page: ProjectPage,                    // cloned widget handles, no RefCell
    pump: FlushPump,
}
impl BookEditor {
    pub(super) fn open(library: Library, id: Uuid, page: ProjectPage) -> stesura_core::Result<Rc<Self>>;
    pub(super) fn refresh_chrome(&self);   // panes, heads, status, banner from one snapshot
    pub(super) fn verify_full(&self) -> bool;   // M6D-10 full compare; refills on mismatch
    pub(super) fn close(self: Rc<Self>) -> Result<(), CloseBlocked>;  // after the pump reported Clean
}

// chapter_registry.rs
pub(super) struct ChapterView { pub(super) start: gtk::TextMark, pub(super) head: gtk::Label,
    pub(super) title: Option<String>, pub(super) words: usize, pub(super) sheet: Option<SheetRect> }
pub(super) struct ChapterRegistry { spans: SpanMap, views: HashMap<Uuid, ChapterView> }

// buffer_render.rs (every function sets and clears BookEditor::applying itself, visibly)
pub(super) fn fill(editor: &BookEditor, layouts: Vec<ChapterLayout>);
pub(super) fn apply(editor: &BookEditor, report: &ChangeReport, layouts: Vec<ChapterLayout>,
                    caret: Option<Position>, reveal: Option<Place>) -> Result<(), RenderMismatch>;
pub(super) fn retag(editor: &BookEditor, layout: &ChapterLayout, range: Range<usize>);
```

`RenderMismatch` means the registry and the buffer disagree after an apply; the caller runs `verify_full`, which refills. `CloseBlocked` carries the `StorageFailure` the session handed back with itself (the editor keeps the session and the banner shows). No function here returns a `Ref` or `RefMut`.

#### 5.1.8 Application: edit bridge and Enter gesture

```rust
// edit_bridge.rs
pub(super) fn connect(editor: &Rc<BookEditor>, buffer: &gtk::TextBuffer);
pub(super) fn sanitize_paste(text: &str) -> Cow<'_, str>;   // CRLF, CR -> LF; drop NUL and U+FFFC

// enter_gesture.rs (pure)
pub(super) enum EnterContext { Paragraph { empty: bool }, StanzaLineEnd, StanzaMidLine, AfterSceneBreak }
pub(super) enum EnterAction { Newline, EndStanza, SceneBreak, ChapterFromBreak }
pub(super) struct EnterGesture { /* last press position, count, instant */ }
impl EnterGesture {
    pub(super) fn press(&mut self, at: Position, context: EnterContext, now: Duration) -> EnterAction;
    pub(super) fn reset(&mut self);
}
```

Bridge outcomes per signal (the table the bridge's unit tests enumerate; "stop" is `stop_signal_emission_by_name` in the before-handler):

| Signal and shape | Session call | Outcome | Bridge action |
|------------------|--------------|---------|---------------|
| any, `applying` set | none | n/a | return at once |
| any, after a refusal in the same user action | none | n/a | stop |
| `insert-text`, text needs sanitising | none | n/a | stop; replay session-first after the emission (source Paste) |
| `insert-text` or `delete-range` inside one chapter | `replace` | `Applied` | pass; after-handler patches registry and retags |
| same | `replace` | `Unchanged` | pass (GTK's own no-op) |
| same | `replace` | `Err(e)` | stop; toast with `error_text::message(e)` wording; mark action refused |
| `delete-range` exactly one separator | `replace` | `BoundaryKey(k)` | stop; idle `join_at_boundary(k)` |
| `delete-range` across chapters | `replace` | `Applied` | stop; nested per-chapter deletions under the guard |
| `end-user-action`, action refused after applied edits | `end_user_action(Abandon)` | report | apply report, restore selection snapshot |
| `end-user-action` otherwise | `end_user_action(Commit)` | `None` | re-arm pump, reset Enter gesture unless the edit was its press |

A `BoundaryKey` never arrives with typed text (EC-26 of M5); a `delete-range` that GTK issues for a selection that covers a separator plus text is the cross-chapter row.

#### 5.1.9 Application: save path

```rust
// flush_pump.rs
pub(super) struct FlushPump { source: RefCell<Option<glib::SourceId>> }
impl FlushPump {
    pub(super) fn rearm(&self, editor: &Rc<BookEditor>);         // after every state-changing call
    pub(super) fn wait_clean(&self, editor: &Rc<BookEditor>, budget: Duration,
                             done: impl FnOnce(WaitOutcome) + 'static);
}
pub(super) enum WaitOutcome { Clean, Failed(StorageFailure), TimedOut }

// save_banner.rs (model pure)
pub(super) enum BannerAction { TryAgain, KeepMine, ReloadAndReapply, CopyAll, Reopen, ShowDetails }
pub(super) struct BannerModel { pub(super) visible: bool, pub(super) title: String,
                                pub(super) actions: Vec<BannerAction> }
impl BannerModel { pub(super) fn from_state(state: &FlushState) -> Self; }

// close_guard.rs (decision pure)
pub(super) enum CloseDecision { Proceed, AskDiscard }
pub(super) fn decide(outcome: &WaitOutcome) -> CloseDecision;
```

`BannerModel::from_state`: `Clean` and `Dirty`, not visible; `Failed(NothingWritten | PartiallyPublished | RecoveryRequired)`, TryAgain and ShowDetails; `Failed(ExternalChange)`, KeepMine, ReloadAndReapply, ShowDetails; `Failed(Unrecoverable)`, CopyAll, Reopen, ShowDetails. `AdwBanner` shows one button: the first action is the banner button and the others are in a menu button beside the banner text, all reachable by keyboard (bible 6.8 keeps "Show details" always available). The dialog of `AskDiscard` is an `AdwAlertDialog` with responses 'Cancel' (default and close response) and 'Close without saving' (`.destructive-action`).

#### 5.1.10 Command line (`src/main.rs`)

```text
stesura                                       run on <XDG data dir>/stesura-development/library
stesura --library-dir DIR                     run on a new library created at DIR
stesura --smoke [--expect-locale it]          unchanged contract, new golden lines
stesura --keyboard-smoke LIBRARY-DIR REPORT   unchanged contract, new report lines
stesura --measure-editor FIXTURE REPORT       only with the test-only fixture feature
```

Errors (usage text, exit 1, nothing touched): `--library-dir` whose DIR exists, whose final component is a symlink, whose parent does not exist, or that is relative; `--measure-editor` whose FIXTURE is not a readable library or whose REPORT exists. `--measure-editor` copies FIXTURE into a temporary directory and never writes to FIXTURE; without a display it reports "not measured" with the reason (FR-80 row).

#### 5.1.11 Actions and shortcuts (`accelerators.rs`)

| Action | Accelerators | Scope | Enabled when | FR |
|--------|--------------|-------|--------------|----|
| `win.undo` / `win.redo` | `<Primary>z` / `<Primary><Shift>z` | page capture (intentional override of `text.undo`, `text.redo`) and window | `can_undo` / `can_redo` | FR-02, FR-11 |
| `win.bold`, `win.italic`, `win.underline` | `<Primary>b`, `<Primary>i`, `<Primary>u` | window | a book is open | FR-42 |
| `win.strike`, `win.flush`, `win.poetry`, `win.body-paragraph` | none (primary menu "Format", F10) | window | a book is open | FR-42, FR-43 |
| `win.rename-chapter` | `F2` | window | a book is open | FR-29 |
| `win.new-chapter` | `<Primary><Shift>n` [ASSUMED, clash-tested] | window | a book is open | FR-31 |
| `win.move-chapter-up` / `win.move-chapter-down` | `<Primary><Shift>Up` / `<Primary><Shift>Down` | BOOK pane only | not first / not last | FR-32 |
| `win.split-chapter`, `win.merge-previous`, `win.delete-chapter` | none (primary menu "Chapter") | window | split: caret not at an atom; merge: not first; delete: more than one chapter | FR-34 to FR-36 |
| `win.toggle-book-pane` / `win.toggle-margin-pane` | `F9` / `<Shift>F9` | window | always | FR-48 |
| `win.next-region` / `win.previous-region` | `F6` / `<Shift>F6` | window | always | FR-49 |
| `win.previous-chapter` / `win.next-chapter` | `<Primary>Page_Up` / `<Primary>Page_Down` | page capture (intentional override of horizontal page moves) and window | not first / not last | FR-51 |
| `win.go-to` | `<Primary>l` | window | a book is open | FR-54 |
| `win.zoom-in`, `win.zoom-out`, `win.zoom-reset` | `<Primary>plus` and `<Primary>equal`, `<Primary>minus`, `<Primary>0` | window | zoom below 200 %, above 50 %, always | FR-27 |
| `win.show-shortcuts` | `<Primary>question` | window | always | FR-58 |
| `win.library` | `<Alt>Left` (kept, OQ-M6-05) | window | a book is open | existing |

Rule of the clash test (FR-59): no accelerator appears twice in the table; none equals a binding of the text view's own shortcut set unless its entry is marked "intentional override" and a test shows the session action wins; none equals a feature action's accelerator; `<Primary><Shift>u` (IBus Unicode entry) and `<Primary>period` / `<Primary>semicolon` (emoji chooser) are reserved.

#### 5.1.12 Smoke and measurement output

- `--smoke` stdout gains one line per scenario, printed after the scenario's assertions, in this order: `Continuous editor: open three chapters, buffer equals projection`; `Continuous editor: typing, cut, paste, drag, delete, IME commit, Undo, Redo`; `Continuous editor: cross-chapter selection and boundary join`; `Continuous editor: structure (new, move, split, merge, rename, delete) with Undo`; `Continuous editor: formatting and Enter gestures`; `Save failure: banner, retry, reconcile, guarded close`. The existing first line changes to describe the session path; the two-chapter refusal disappears. Lines carry no counts or timings (assessment anti-pattern).
- The fixture smoke (`--features fixture`) keeps its recovery line and adds `Save failure: partial publish recovered, text kept`.
- `--keyboard-smoke` report lines add `Action(name)` for every action of 5.1.11; new names are added to `FOCUS_NAMES` and the `Line` table test.
- `--measure-editor` writes a plain report: hardware (CPU model, cores, RAM), toolchain, profile and flags, fixture content hash, then p50 and p95 of input-to-render, edit-handler time and sheet snapshot time, open time, closing-flush time and resident memory.

### 5.2 Data model changes

On-disk format: **none.** Marks, flush paragraphs, stanzas and section breaks are already part of the M4 model and its Markdown (`docs/FILE-FORMAT.md`); this milestone only creates them from the interface. No migration, no backfill, no downtime.

```text
Core public API (stesura-core)
+ editing_session::{SpanMap, SpanStep, UserActionEnd, BlockLook, FormatRequest}       (added)
+ EditingSession::{begin_user_action, end_user_action, format, insert_scene_break,
                   end_stanza, chapter_from_scene_break, request_flush}              (added)
+ manuscript::layout::{ChapterLayout, BlockLayout, BlockKind, MarkRun, MarkSet,
                       InlineAtom, Mark, ParagraphStyle}                               (added)
+ Manuscript::{chapter_layout, chapter_len}; manuscript::words::count_words           (added)
~ editing_session::history (crate-private): mark and fold since a mark                (modified, internal)
~ document::edit (crate-private): flatten and rebuild items visible to document::format (modified, internal)
- #![allow(dead_code)] in session modules now reached by the interface                (removed)

Application crate (internal, no external consumer)
- src/ui/editor_view.rs, src/ui/projected_action.rs, src/ui/smoke/projected_group.rs (removed)
~ Workspace: current: RefCell<Option<OpenedBook>> -> book: RefCell<Option<Rc<BookEditor>>>,
  pending and editor fields removed                                                   (modified)
~ SHELL_ACCELERATORS: moved from window.rs to accelerators.rs, extended               (modified)
- smoke scenario refuses_two_chapters and its msgid                                    (removed)
~ tests/golden/smoke-en.txt, smoke-en-fixture.txt: lines of 5.1.12                     (modified, breaking for the golden diff)

Build and packaging
+ Cargo.toml [profile.release] opt-level = 3, debug = false, lto = "thin",
  codegen-units = 1, panic = "unwind"                                                  (added)
~ flatpak manifest build-commands: "cargo build --frozen --release",
  "sh data/install.sh target/release/stesura /app"                                     (modified, breaking for test_flatpak pins)
+ crates/stesura-core Cargo.toml [[example]] long_book                                 (added)
~ application.yml: release-profile smoke, root-crate test floor, keyboard-script unit
  tests, synthetic-long-book artifact                                                  (modified; test_packaging gates follow)

Settings and data
  library.toml: unchanged. Pane widths, zoom and caret memory: per run in memory only
  (OQ-M6-13, OQ-M6-15, OQ-M6-16); nothing new is persisted.

Migration: reversible (code-only; no stored data changes)
Backfill:  no
Downtime:  none
```

Breaking changes: (1) the golden smoke output (consumers: the `application.yml` diff steps, updated in the same change); (2) the pinned Flatpak build commands (consumer: `tests/test_flatpak.py`, updated in the same commit with mutation tests); (3) removal of the one-chapter refusal path and its msgid (consumers: smoke and catalogs). No public core item is removed or changed in type.

### 5.3 Events / Messages (if applicable)

Signals and callbacks consumed, all on the GTK main thread:

```text
Event: GtkTextBuffer insert-text, delete-range (connected before the default handler, and after)
Payload: iterators, text
Producer: GtkTextView input, IME commit, DnD, GTK paste of the primary selection
Consumers: edit_bridge
Ordering: synchronous, in emission order; nested emissions from buffer_render are ignored by the applying guard
Idempotency: not required; each emission is one decision; a stopped emission changes nothing

Event: GtkTextBuffer begin-user-action, end-user-action
Payload: none (depth tracked by the bridge)
Producer: GtkTextView
Consumers: edit_bridge -> EditingSession::{begin_user_action, end_user_action}
Ordering: properly nested by GTK; only the outermost pair folds
Idempotency: an end without a begin is rejected by the core and counted as a dropped edit

Event: GtkTextBuffer mark-set (insert mark), GtkTextView preedit-changed
Payload: new caret iterator, preedit text
Producer: GtkTextView
Consumers: enter_gesture reset, corner_status, book_pane highlight, margin_pane, caret_memory
Ordering: after the edit that moved the caret; consumers read the registry, never the session
Idempotency: required; repeated values cause no work beyond a label update

Event: glib timeout (flush deadline), idle (deferred join, word recount, sanitised replay)
Payload: Weak<BookEditor>
Producer: flush_pump, edit_bridge
Consumers: same modules
Ordering: the deferred join and sanitised replay are HIGH-priority idles, so they run before the next input event; a stale idle (book closed, Weak gone) does nothing
Idempotency: required; a deadline that fires early polls once and re-arms

Event: window notify::is-active (false), close-request; library return action
Payload: none
Producer: AdwApplicationWindow
Consumers: flush_pump (request_flush, full verify), close_guard
Ordering: close-request returns Stop until the guard decides; one guard at a time

Event: adw::StyleManager notify::high-contrast, notify::dark; vadjustment value-changed; notify::width; zoom actions
Payload: none
Producer: Libadwaita, GtkScrolledWindow, actions
Consumers: page_theme (reload), manuscript_view (queue_draw), chapter_heads (reposition)
Ordering: coalesced into the next frame by queue_draw and queue_allocate; no tick callback
Idempotency: required
```

Internal state messages: `FlushState` is read, never pushed; `BookEditor::refresh_chrome` is called after every session call and every poll, and each consumer derives its view from the snapshot it receives (banner, status, panes), so a missed call is corrected by the next one.

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

<!-- OWNER: sp-architect.
     States that require special handling.
     Must include at minimum: empty-state, error-state, and concurrency cases. -->

UI states use the bible's components and states, written as `Component/state`: `ManuscriptPage/default`, `ManuscriptPage/empty-chapter`, `ManuscriptPage/read-only-content` (bible 6.4), `Feedback/reversible` (`AdwToast` with Undo), `Feedback/irreversible` (`AdwAlertDialog`), `Feedback/save-error` (`AdwBanner`) (bible 6.8), `CornerStatus/desk`, `CornerStatus/pane-footer`, `CornerStatus/subtitle`, `CornerStatus/dimmed` (bible 6.2), `SidePanes/current-chapter` (bible 6.3), `GoTo/no-match` (bible 6.1). Gaps are marked `CANON GAP` and listed after the table.

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| **Empty states** | | |
| EC-01 | A new book (one empty chapter) is opened | `ManuscriptPage/empty-chapter`: head space (untitled, no label text), `page.pad-top`, one empty line with the caret, `page.pad-bottom`; corner status "0 words · Saved"; `win.undo`, `win.redo`, `win.merge-previous`, `win.delete-chapter`, move up and down insensitive. |
| EC-02 | Empty chapters in the middle and at the end of a long book | Each shows `ManuscriptPage/empty-chapter`; the inter-sheet space hangs on the previous chapter's last paragraph, so an empty last chapter still gets its full sheet; sheets never overlap (pixel oracle). |
| EC-03 | An untitled chapter | The head space is reserved with no overlay text; the BOOK row, the MARGIN title and the heading's accessible name read 'Untitled chapter' (translated); F2 opens an empty entry. |
| EC-04 | Ctrl+Z or Shift+Ctrl+Z with nothing to undo or redo | The actions are insensitive, so the page capture controller does not consume the key and the text view's own binding is also off (native undo disabled): nothing changes and no message appears. |
| EC-05 | Ctrl+B, Ctrl+I or Ctrl+U with no selection | `format` returns `Unchanged`; nothing is recorded and no message appears. Limitation recorded in the M6 checkpoint: typing after the toggle is not marked (pending marks need a core addition; owner decision). |
| EC-06 | Ctrl+L when no title matches the typed text | `GoTo/no-match`: an empty list with 'No chapter matches' (translated); Enter does nothing; Esc closes and returns caret, selection and scroll (FR-50). |
| EC-07 | A book with one chapter | Backspace at the start of the book and Delete at its end produce no boundary key and change nothing; merge, delete and move actions are insensitive; `execute(Delete)` reached through a test hook returns `Rejected` and a toast says a book keeps at least one chapter. |
| EC-08 | A paste whose text is empty after sanitising (only NUL or U+FFFC) | No session call, no history entry, no message (the clipboard had nothing usable). |
| **Error states** | | |
| EC-09 | An edit the session refuses (selection starts inside an unknown inline, or covers a kept block) | The emission is stopped before GTK applies it: buffer, caret, selection and history unchanged; a toast without Undo with the variant wording of `error_text::message`, announced politely; focus stays in the text. `CANON GAP` (refused-action pattern, OQ-M6-14). |
| EC-10 | Typing over a selection whose deletion is refused | The refusal marks the user action; GTK's following insert of the typed text is stopped too, so nothing is typed into the unchanged selection; one toast. |
| EC-11 | A user action whose first edit applied and whose second is refused (for example a drag whose drop lands inside an unknown inline) | `end_user_action(Abandon)` returns the report; the view re-renders those chapters and restores the selection snapshot; the history has no entry for the action; buffer equals projection. |
| EC-12 | Backspace at the start of a titled chapter, or Delete before a chapter that opens with a marked section | `BoundaryOutcome::Refused` after the emission; nothing changes; the toast wording names the reason (titled or marked, different texts). |
| EC-13 | The barrier flush of a join assigns a section identity to the absorbed chapter (first refusal check passed, second fails) | The session returns `Refused(MarkedSection)` after the barrier; the text is durable, nothing else changed; the marked-section wording appears. |
| EC-14 | The barrier flush before a structural command or a structural Undo fails | `SessionError::Storage`: buffer, registry and history unchanged; `Feedback/save-error` appears from the next state read; the command is not retried automatically; the author can repeat it after resolving the banner. |
| EC-15 | `Failed(ExternalChange)` | `Feedback/save-error` with 'Keep my text' and 'Load the file and reapply my edits' and 'Show details'; no deadline is armed and no retry runs (FR-67, 10-minute injected-clock test); edits stay accepted and recorded; corner status 'Not saved'. |
| EC-16 | `reconcile` succeeds | History is empty (Undo insensitive); the buffer is refilled from the session; the caret returns to the same chapter and the nearest offset (end of chapter if shorter); conflicts are named in a toast with the count of retained chapters (`ChapterConflict` wording); the banner disappears when the state is `Clean` or `Dirty`. |
| EC-17 | `reconcile` fails again (another external change, damaged conflicts area) | The banner stays with the state the session reports; prose, history and buffer unchanged; the author may choose again. |
| EC-18 | `Failed(Unrecoverable)` (journal corrupt, book unreadable) | `Feedback/save-error` with 'Copy all text', 'Reopen book', 'Show details'. 'Copy all text' puts `manuscript().project().text` on the clipboard and confirms with a toast; 'Reopen book' calls `retry_recovery`, then closes this editor and opens a new one on the same id; a failed retry keeps the banner and the prose. |
| EC-19 | A retryable failure that persists (read-only library directory) | The session retries every 800 ms on its own schedule; the banner stays visible with unchanged text (no flicker on each failed retry) and is announced once per state change, not per retry; 'Try again' calls `request_flush`. |
| EC-20 | The clipboard cannot be written during 'Copy all text' | A toast says the text could not be copied; the banner and the prose stay. |
| EC-21 | The release consistency check (or the debug full compare) finds the buffer different from the session | The buffer is refilled from the session (session text wins, nothing is lost), the caret is restored by position, a toast says the page was refreshed, the refill counter increases; the smoke fails on any refill. |
| EC-22 | 'Set as poetry' on an empty paragraph or one starting with a space | `ProtectedContent`; toast "Write the first line before setting it as poetry" (or the space variant); nothing changes. |
| EC-23 | Rename with a blank entry, surrounding spaces, or a control character | Blank (after trimming) clears the title (`Rename { title: None }`); surrounding spaces are trimmed; `InvalidTitle` keeps the popover open with the error wording under the entry; Esc cancels and returns the caret. |
| EC-24 | 'Split chapter here' with the caret inside an unknown inline or on a kept block | `Rejected(ProtectedContent)`; toast; nothing changes. At offset 0 the whole text moves to the new chapter and the original becomes `ManuscriptPage/empty-chapter`; at the end it equals 'New chapter'. |
| EC-25 | A third Enter whose `chapter_from_scene_break` is refused, or whose barrier fails | The scene break stays (second-press state), a toast or the banner explains; the gesture count resets. |
| EC-26 | 'Close without saving' chosen in the close dialog | The editor is dropped without `close`: the session's `Drop` waits for the job in flight (that write completes) and writes nothing else; the unsaved edits after it are lost, which the dialog text states. |
| EC-27 | Close or library return while the flush does not reach `Clean` within 2 s (slow disk, job in flight) | `WaitOutcome::TimedOut`: the window stays, the status shows 'Saving', `Feedback/irreversible` asks 'Cancel' or 'Close without saving'; Cancel returns focus and caret to the page. |
| EC-28 | A book cannot be opened (lock held by another process, recovery required, invalid book) | No editor is created; the shelf shows the existing recovery prompt or the translated `error_text` message; other books still open. |
| EC-29 | `--library-dir` pointing at an existing directory, a symlink, a relative path or a missing parent | Usage text and exit 1; nothing is created or read (FR-73). |
| **Concurrency and re-entrancy** | | |
| EC-30 | Typing while a flush job is in flight | Edits are applied in memory and the state stays `Dirty`; one further flush follows with the latest text (FR-18 of M5); the pump re-arms at the reply-poll interval. |
| EC-31 | A structural command while a job is in flight | The session's barrier waits for the job on the main thread: this is the only wait on the main thread outside close, and it is measured with the closing-flush figure (NFR-03); the page shows no partial state. |
| EC-32 | `buffer_render` writes emit `insert-text`, `delete-range`, `mark-set` and `changed` | The bridge returns at once while `applying` is set; caret consumers defer to the refresh after the apply; no session call happens during an apply (counter stays 0); no borrow is held (no `BorrowMutError`). |
| EC-33 | A deferred idle (boundary join, sanitised replay, word recount) fires after the book was closed or replaced | `Weak<BookEditor>` fails to upgrade, or the editor id differs from the queued id: nothing happens. |
| EC-34 | An input event arrives while a deferred join is queued | The join runs at HIGH idle priority before the next input event; if a later edit still arrives first (test hook), it is decided against the unchanged buffer and session, which are equal because the join was not applied yet. |
| EC-35 | Undo, Redo or a structural action while an IME preedit is shown | The action resets the input method context first (`reset_im_context`), discarding the preedit, then runs; a preedit never reaches the session (FR-10). |
| EC-36 | Enter during IME composition | The gesture controller propagates the key to the input method and does not count it (FR-41). |
| EC-37 | Drop onto the dragged selection itself, or a drop with no net change | `Unchanged` for both edits, so the fold records nothing and redo stays available. |
| EC-38 | The toast 'Chapter deleted' with Undo is visible and the author types | The next session change dismisses the toast, so its Undo can never revert the typing; Ctrl+Z still undoes in history order. |
| EC-39 | Key repeat of Ctrl+Z across several structural entries | Each structural Undo runs its barrier in turn; repeats are processed one per main-loop dispatch; buffer equals projection after each (FR-11 row). |
| EC-40 | A file of the book is changed by another program while the book is open and clean | Nothing is detected until the next write: the next flush reports `ExternalChange` (no file watching in M6); the session text is never overwritten silently. |
| EC-41 | Second process on the same library (only the smoke uses `NON_UNIQUE`) | The core's per-book lock makes the second open fail with its error wording; the first editor is not affected. |
| **Layout, typography and canon states** | | |
| EC-42 | A 200-character title, or a title that wraps at 200 % text scale | The head overlay wraps inside the sheet width; the gap above the chapter grows by the label's extra height (re-measured on resize and zoom), so the head never overlaps the first paragraph. |
| EC-43 | A chapter that holds only a kept block, or text adjacent to one | `ManuscriptPage/read-only-content`: the block widget is focusable and announced read-only; typing that would join text to the atomic block is refused (EC-09 path); 'New chapter' remains the way to continue. Limitation recorded. |
| EC-44 | Window narrower than `page.width` plus 48 px; below 720 sp; below 600 sp | The sheet fills the window with `page.pad-x` 24 px and no horizontal scrolling; both split views collapse and panes overlay the page (Esc closes an overlaid pane and returns the caret); `CornerStatus/subtitle` below 600 sp, skipped by F6. |
| EC-45 | Zoom at 50 % or 200 % | The limit action is insensitive; Ctrl+0 returns to 100 %; tag metrics, sheet and heads scale together; the caret's line stays in view. |
| EC-46 | System high contrast switched while a book is open | `PageTheme` reloads the stylesheet: sheet `#ffffff`, ink `#000000`, muted ink equal to ink, 1 px ink edge; dimming is off (`CornerStatus/dimmed` not entered); no buffer change. |
| EC-47 | Animations disabled | Dimming and pane reveal are instant (Libadwaita honours the setting); nothing else animates while typing (bible 7). |
| EC-48 | Word counts with elisions, digits, U+FFFC atoms, and a 1-word or 0-word book | Counts follow `count_words` (l'amico = 2, U+FFFC = 0); plural forms through `ngettext`; the total equals the sum of chapter counts; recount happens on one idle per main-loop turn for the touched chapters only. |
| EC-49 | Enter presses separated by another key, a caret move, a paste or a pause beyond the grouping gap | The count resets, so the next Enter is a plain paragraph (OQ-M6-08). Enter at the end of a stanza line calls `end_stanza`; mid-line it splits the line through the normal typing path. |
| EC-50 | Undo after the third Enter, then again, then again | First Undo: back to the scene-break state (one entry, composite); second: the empty paragraph; third: the single paragraph (OQ-M6-07). |
| EC-51 | Caret return after an excursion during which the book changed (rename from the popover, a reconcile) | Positions are re-resolved through the registry; when the chapter no longer exists the caret goes to the start of the nearest following chapter; scroll restores the same chapter's place. |
| EC-52 | A chapter head overlay and the text view's AT-SPI text | Heads are overlay children with role heading level 1 in chapter order, so Orca reaches them by heading navigation and through the BOOK pane (FR-30); their order against the text region is recorded as an owner-check item, not claimed from Xvfb. |

Canon gaps raised by this design (for FR-82 and section 8; sp-architect does not edit section 8):

<!-- CANON GAP: bible 6.8 has no pattern for a refused action (boundary join, protected edit, poetry on an empty paragraph); assumed a short AdwToast without Undo, announced (OQ-M6-14). -->
<!-- CANON GAP: bible 6.8 gives AdwBanner one "Show details" action, but the failure classes need up to three actions (Keep my text, Load the file and reapply my edits, Show details); assumed the first action as the banner button and the rest in a menu button beside it. -->
<!-- CANON GAP: bible 6.1 header centre is an AdwViewSwitcher of four views; with one view the centre shows the book title (OQ-M6-12). -->
<!-- CANON GAP: bible 4.3 type.body.align asks for language hyphenation; GtkTextView gives justification but no hyphenation guarantee (OQ-M6-09). -->
<!-- CANON GAP: bible 6.3 binds Shift+Ctrl+Up/Down to reorder; on the page these keys extend the selection by paragraph in GtkTextView, so they are scoped to the BOOK pane here. -->
<!-- CANON GAP: the bible names no accelerator for "New chapter"; Shift+Ctrl+N is assumed and clash-tested. -->
<!-- CANON GAP: placeholders (bible 4.2, 6.7) are drawn in M6 only as read-only chips so that files holding them open; their interaction is M7. -->

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

Canon present (`docs/canon/ui-design-bible.md`): no canon-absent notice is needed. Every bullet ends with an id and the FR, EC and NFR ids it covers; the coverage maps at the end of 7.2 are derived from those ids.

**How the strategy is layered (where each test lives and how it runs)**

| Layer | Where | Runs in CI as | What it may touch |
|-------|-------|---------------|-------------------|
| L1 core unit and integration | `crates/stesura-core/src/**` (`#[cfg(test)]`), real `Library` in a temp directory | `cargo test --locked -p stesura-core`, counted floor 873 (never lowered; raised in the same commit that adds the tests, to the counted value) and `ignored == 0` | no GTK, injected clock, fault injection through the existing store hooks |
| L2 root-crate pure units | `src/ui/*.rs` `#[cfg(test)]`, functions that take plain values (decision tables, state machines, wording, parsing, geometry, token maths) | a new `cargo test --locked -p stesura` step with its own counted floor and `ignored == 0` (FR-79; value taken from the count once the tests exist, OQ-M6-23), plus the keyboard-script unit tests | **no GTK initialisation**: the Rust test harness runs each test on its own thread and GTK needs the main thread, so any test that needs a widget is an L3 scenario |
| L3 GTK scenarios | `src/ui/smoke/*.rs` driven by `--smoke`, one golden line each, diffed against `tests/golden/smoke-en.txt` and `smoke-en-fixture.txt` | `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` in debug and in the release profile | real signals from the view (IM commit, clipboard, key bindings, drag), the production editor, the fixture-gated fault hooks |
| L4 keyboard and locale | `tests/keyboard_smoke.py` (xdotool, 60 s budget, run twice), Italian smoke | existing steps, extended | real key events, no pointer |
| L5 contracts | `tests/test_*.py` (packaging, Flatpak, features, catalogs, documentation) with mutation tests | existing Python steps | files and workflows only |
| L6 measurement | an ordinary core test and the `--measure-editor` command (feature `fixture`) | ordinary test or CI command, never `#[ignore]`; thresholds enforced only when an environment switch is set (M5 pattern), figures always recorded | the 150,000-word fixture |
| L7 owner check 1 (MC-03) | `docs/testing/owner-check-1.md`, a manual checklist (7.3.1) | not run in CI, result stays open | real GNOME Wayland, IBus, Orca |

**Rules that apply to every test below**

- Deterministic fixtures: fixed seeds (`0x5EED_0006`), the injected clock for every time-dependent assertion, Unicode samples `È🌱` and `漢é`, empty chapters and a trailing chapter in every multi-chapter fixture. No real manuscript, no network.
- Failure injection is behind the test-only `fixture` feature or `cfg(test)` and is absent from the shipped binary (FR-74 row, `tests/test_features.py`).
- Hooks and counters the acceptance rows rely on (whole-book projection counter, full-compare counter, refill counter, scan counter, idle-redraw counter, `flush_and_wait` counter, disk-operation counter, session-call counter during an apply, started-job counter) are part of the testable design: they live in `ConsistencyStats` or in `cfg`-gated test hooks and are listed in OQ-M6-QA-17.
- TDD per AGENTS.md section 2: each bullet is authored first and its failure observed before the code; a red or green run is reported only when it was observed.
- Security baseline applied: input validation at the boundaries that exist here (paste text, `--library-dir`, titles, clipboard text), error-message safety (no path, OS text or manuscript text), least privilege (no new Flatpak permission, library isolation trace), no secrets.
- Out of automated reach, said once: Orca speech, IBus composition, real Wayland behaviour, owner-hardware latency and feel. The tests assert structure (AT-SPI nodes, live-region properties, IM-context commit) and the owner check carries the rest.

**Core: spans (`editing_session/span_map.rs`)**

- [ ] `SpanMap::from_manuscript` — three chapters, the middle one empty: spans are consecutive in manifest order with exactly one scalar between neighbours, `len()` equals `project().text.chars().count()`, and a book of one empty chapter gives span `0..0` and `len() == 0`. (U-01; covers FR-13, EC-01, EC-02)
- [ ] `SpanMap::span and SpanMap::chapters` — `span(unknown uuid)` returns `None`; `chapters()` yields every chapter once, in manifest order, after a reorder. (U-02; covers FR-13)
- [ ] `SpanMap::position` — for every offset `0..=len()` on a manuscript with an empty middle chapter and an empty last chapter the result equals `Projection::position(offset)` (same tie-break at separators and empty chapters); `len() + 1` returns `Error::InvalidLocation`. (U-03; covers FR-13, EC-02)
- [ ] `SpanMap::offset` — is the inverse of `position` for every offset; a `Position` with an unknown chapter, or an offset past its chapter length, returns `Error::InvalidLocation`; with text `È🌱漢é` the offsets count Unicode scalars, not bytes or UTF-16 units. (U-04; covers FR-13, FR-05)
- [ ] `SpanMap::apply (text reports)` — an insert, a delete and a replace in the first, a middle and the last chapter, and a deletion crossing two and three chapters (several `ChapterChange` values): after each `apply` the map equals `SpanMap::from_manuscript(after)` and the span lengths plus separators sum to the projection length. (U-05; covers FR-13, FR-05)
- [ ] `SpanMap::apply (failure)` — a change that names an unknown chapter, a range past the chapter length, and a report with `structure_changed == true` return `InvalidLocation`, `InvalidLocation` and `InvalidStructuralEdit`; the map is equal to a clone taken before the call in all three cases. (U-06; covers FR-13, FR-12)
- [ ] `SpanMap::diff` — for the reports of Rename, Reorder (up and down), Delete (first, middle, last chapter), Split, a boundary join and the Undo and Redo of each: applying the returned `SpanStep` list in order to a shadow list of chapter ids and lengths gives `SpanMap::from_manuscript(after)`; `Remove` of the first chapter removes the separator after it, any other removes the one before it; a pure rename yields no `Insert` or `Remove`. (U-07; covers FR-13, FR-37, FR-11)
- [ ] `SpanMap::diff (failure)` — a report that does not lead from the current ids to the ids of `after` (stale report, wrong manuscript) returns `InvalidStructuralEdit` and leaves the map unchanged, so the caller refills. (U-08; covers FR-13, EC-21)
- [ ] `SpanMap model test with a session` — with a fixed seed (`0x5EED_0006`), 2,000 random text edits (ASCII, `È🌱`, `漢é`, empty chapters, across boundaries), 200 random structural commands and 400 Undo or Redo calls on a real `EditingSession` over a temp library: after every call the map patched by `apply` or `diff` equals a fresh map and `Manuscript::chapter_len` of each touched chapter equals the span length. (U-09; covers FR-13, FR-11, FR-12, NFR-05)

**Core: layout and words (`manuscript/layout.rs`, `manuscript/words.rs`)**

- [ ] `Manuscript::chapter_layout (blocks)` — a chapter with a body paragraph, a flush paragraph, a scene break, a paragraph after the break, a three-line stanza and a kept block: `text` equals the chapter span of the projection; `blocks` are ordered, do not overlap and cover the text except the separators between blocks; kinds are `Paragraph(Body)`, `Paragraph(Flush)`, `SceneBreak` (range length 1, the U+FFFC), `Paragraph(Body)`, three `StanzaLine` with `first` true only on the first line and `last` true only on the last, and `Kept`. (U-10; covers FR-23, FR-24, FR-28, FR-43)
- [ ] `Manuscript::chapter_layout (opens_section)` — `opens_section` is true for the first text block of the chapter and for the first text block after a scene break, false for every other block, and false for the scene break itself. (U-11; covers FR-23)
- [ ] `Manuscript::chapter_layout (marks and atoms)` — overlapping bold and italic give three maximal `MarkRun`s; two adjacent runs with equal mark sets are merged; unknown inlines appear in `kept_inlines` with their text range; a placeholder and an anchor appear in `atoms` with one scalar each; an empty chapter returns empty `blocks`, `marks`, `kept_inlines` and `atoms`. (U-12; covers FR-28, FR-42, FR-43, EC-21, EC-43)
- [ ] `Manuscript::chapter_layout and chapter_len (failure)` — an unknown chapter UUID returns `Error::InvalidLocation` for both; for every chapter of the three-chapter manuscript `chapter_len(id)` equals the length of `span(id)` of a fresh `SpanMap`. (U-13; covers FR-13, FR-12)
- [ ] `count_words` — `"l'amico"` = 2, `"dell'anno"` = 2, `"Hello world"` = 2, `"1984"` = 1, `"漢é"` = 1, a word with a combining mark = 1, a string of only U+FFFC = 0, `""` = 0, whitespace only = 0, an emoji only = 0; a typographic apostrophe `’` behaves like `'` [ASSUMED, OQ-M6-QA-12]; text with U+FFFC between letters counts the letters on both sides as two words. (U-14; covers FR-53, EC-48)
- [ ] `count_words (additivity)` — for the 100-chapter fixture the total shown by the status equals the sum of `count_words` per chapter, and the sum is within 1 % of 150,000. (U-15; covers FR-53, FR-74, EC-48)

**Core: user actions (`editing_session/user_action.rs`)**

- [ ] `EditingSession::begin_user_action / end_user_action(Commit)` — a begin, two `replace` calls (delete a selection, insert typed text) and a commit yield exactly one history entry with `before` equal to the text at begin and `after` equal to the live text; one Undo restores the text from before the begin, one Redo reapplies both edits. (U-16; covers FR-05, FR-06, FR-10)
- [ ] `end_user_action with a single edit` — a begin, one typed character and a commit leave the grouping policy unchanged: five such actions in a row with the injected clock inside the gap coalesce into the same group as five plain `replace` calls. (U-17; covers FR-03)
- [ ] `end_user_action (nesting)` — three nested begin calls and three ends: nothing folds until the outermost end; an inner end never closes the action. (U-18; covers FR-05, FR-14)
- [ ] `end_user_action(Abandon)` — after one applied edit and one refused edit the text and history equal the state at begin, the returned report restores exactly the recorded edits (applying it to the pre-begin projection gives the live projection back), and a pending redo from before the begin survives only when nothing was recorded. (U-19; covers FR-09, EC-11)
- [ ] `end_user_action (failure paths)` — an end without a begin returns `Error::InvalidStructuralEdit` and changes nothing; `Commit` returns `Ok(None)`; `Abandon` with nothing recorded returns `Ok(None)` and keeps the redo stack. (U-20; covers FR-09, EC-37)
- [ ] `end_user_action (structural call inside)` — `execute(Rename)` or `join_at_boundary` between begin and end closes the action first: the fold never contains a structural step and the structural step is its own entry. (U-21; covers FR-37, FR-07)
- [ ] `end_user_action (no-op fold)` — a drop whose two edits both return `Unchanged` records nothing, and the redo stack is preserved. (U-22; covers FR-06, EC-37)
- [ ] `history cap with folds` — 60 folded actions with the injected clock leave at most 50 entries and the oldest are dropped; Undo of the 50th returns the text of entry 11. (U-23; covers FR-11, FR-03)

**Core: formatting (`document/format.rs`, `editing_session/formatting.rs`)**

- [ ] `EditingSession::format(ToggleMark)` — on when any typed scalar in the range lacks the mark, off when all have it: a range half bold becomes all bold, the next call makes it plain; the visible text is unchanged and the report lists the chapter with `old.len() == new_len`; each successful call is one closed history entry marked for the next flush. (U-24; covers FR-42, FR-44)
- [ ] `format (canonical nesting)` — bold applied over an italic range and italic over a bold range both give "Strong around Emphasis" runs; underline and strike nest in the order Strong, Emphasis, Underline, Strike; `Paragraph::new` accepts the result. (U-25; covers FR-42)
- [ ] `format (failure and boundary)` — an empty range returns `Unchanged` and records nothing (EC-05); a range that covers, starts or ends inside an unknown inline, a range covering an unknown block, and a range that crosses a span boundary without a valid model return `ProtectedContent` with text, marks and history unchanged; a reversed range, an offset past the end and an unknown chapter return `InvalidLocation`. (U-26; covers FR-42, FR-28, EC-05, EC-09)
- [ ] `format (across chapters)` — one ToggleMark over a selection from chapter 1 to chapter 3 marks each chapter part, keeps boundaries and titles, and Undo removes it in one step. (U-27; covers FR-42, FR-05)
- [ ] `EditingSession::format(SetLook)` — Poetry over three paragraphs of one chapter makes one stanza of three lines; Flush sets `ParagraphStyle::Flush`; Body over a stanza turns every touched line into a paragraph; a look already in place returns `Unchanged`; one Undo restores all three paragraphs. (U-28; covers FR-43)
- [ ] `format SetLook(Poetry) failure` — an empty paragraph, a paragraph whose first character is a space or a tab, and a range over an unknown block return `ProtectedContent` with nothing changed (MR-03). (U-29; covers FR-43, EC-22)
- [ ] `Markdown round trip of formatted chapters` — after `format` calls and a flush the chapter file renders to Markdown that parses back to an equal model (marks, flush, stanza); the on-disk bytes after reopen equal the bytes before. (U-30; covers FR-44)
- [ ] `EditingSession::insert_scene_break` — on an empty text paragraph: the report is `old: at..at, new_len: 2`, the paragraph becomes a scene break followed by an empty body paragraph, the caret position returned is that paragraph; on a non-empty paragraph, on a scene break and on an unknown chapter it returns `InvalidLocation` with nothing changed. (U-31; covers FR-39, EC-25)
- [ ] `EditingSession::end_stanza` — at the end of a stanza line: new_len 1, an empty body paragraph follows and later lines form a stanza after it; mid-line, at a non-stanza position and past the end return `InvalidLocation` unchanged. (U-32; covers FR-38, EC-49)
- [ ] `EditingSession::chapter_from_scene_break` — at the empty paragraph after a scene break: the break is removed and a new untitled chapter starts with that paragraph as one history entry; Undo returns to the scene-break state, a second Undo to the empty paragraph, a third to the single paragraph (OQ-M6-07). (U-33; covers FR-40, EC-50)
- [ ] `chapter_from_scene_break (failure)` — a position not right after a scene break returns `SessionError::Rejected(InvalidLocation)`; with an injected barrier failure it returns `SessionError::Storage` and text, history and chapter list are as before. (U-34; covers FR-40, EC-25)

**Core: flush request (`flush_schedule.rs`, `flush_worker.rs`)**

- [ ] `EditingSession::request_flush` — a dirty session with no job in flight starts a job at once and returns without waiting (a worker blocked by the test double does not block the call); the returned state equals what `poll` returns next. (U-35; covers FR-16, FR-63)
- [ ] `request_flush (no-op states)` — a clean session, a job already in flight, `Failed(ExternalChange)` and `Failed(Unrecoverable)` leave the state, the counters of started jobs and the deadline as they were. (U-36; covers FR-67, EC-15, EC-19)
- [ ] `request_flush (retryable failure)` — after a retryable failure it makes the pending flush due now; the next poll after the injected fault is cleared reports `Clean`. (U-37; covers FR-63, EC-19)
- [ ] `schedule after ExternalChange and Unrecoverable` — with the injected clock advanced by 10 minutes no job starts and `next_flush_deadline` is `None`. (U-38; covers FR-67, NFR-06, EC-15)

**Application: pure units (root crate `stesura`, no GTK initialisation)**

- [ ] `enter_gesture::EnterGesture::press` — on an empty paragraph the presses return `Newline`, `SceneBreak`, `ChapterFromBreak` in that order; a fourth press after the chapter is created returns `Newline`; a press at another position, after `reset`, or after a pause longer than the grouping gap restarts the count so the next press is `Newline`. (U-39; covers FR-38, FR-39, FR-40, FR-41, EC-49)
- [ ] `EnterGesture::press (contexts)` — `StanzaLineEnd` returns `EndStanza` on the first press; `StanzaMidLine` returns `Newline`; `Paragraph { empty: false }` returns `Newline` and does not start the scene-break count; a context of `AfterSceneBreak` with count 1 returns `ChapterFromBreak`. (U-40; covers FR-38, EC-49)
- [ ] `EnterGesture::reset and IME rule` — `reset` after one press makes the next press `Newline`; the key controller does not call `press` while a preedit is active (the decision function over `(preedit_active, key)` returns "propagate to the input method" with no state change). (U-41; covers FR-41, EC-36)
- [ ] `edit_bridge::sanitize_paste` — `"a\r\nb"` and `"a\rb"` become `"a\nb"`; NUL and U+FFFC are removed; clean text returns `Cow::Borrowed`; text of only NUL and U+FFFC returns an empty string; `È🌱漢é` is untouched; a 2 MB paste is processed in time linear in its size (checked with a 1 MB and a 2 MB input, ratio below 3). (U-42; covers FR-04, EC-08)
- [ ] `edit_bridge decision table` — a pure function over `(applying, refused_in_action, signal shape, session outcome)` returns the bridge action of the table in 5.1.8 for each of its ten rows, including "stop and idle `join_at_boundary`" for `BoundaryKey` and "stop, nested per-chapter deletions" for a cross-chapter `delete-range`; a row with `applying` set always returns "return at once". (U-43; covers FR-05, FR-07, FR-09, FR-14, EC-10, EC-32)
- [ ] `edit_bridge (refusal state)` — after a refusal in one user action every later signal of that action is stopped and no session call is made (counter 0); the refusal flag is cleared at `end-user-action`. (U-44; covers FR-09, EC-10, EC-11)
- [ ] `save_banner::BannerModel::from_state` — for every `FlushState` value and every `StorageFailure` class: `Clean` is hidden; a retryable `Failed` shows with `TryAgain` and `ShowDetails`; `ExternalChange` shows `KeepMine`, `ReloadAndReapply`, `ShowDetails`; `Unrecoverable` and `requires_reopen` show `CopyAll`, `Reopen`, `ShowDetails`; the `match` has no wildcard arm (the test enumerates variants so a new variant breaks compilation). (U-45; covers FR-60, FR-62, FR-63, FR-64, FR-65, NFR-06)
- [ ] `save_banner presenter transitions` — `Failed` then `Flushing` then `Failed` with the same failure keeps the banner visible with unchanged text and issues one announcement, not three (EC-19); `Failed` then `Clean` hides it; `Failed(ExternalChange)` then `Dirty` (typing) keeps it; the model never depends on the return value of one call (FR-62) [see OQ-M6-QA-01]. (U-46; covers FR-62, EC-15, EC-19)
- [ ] `close_guard::decide` — `WaitOutcome::Clean` returns `Proceed`; `Failed(f)` for each `StorageFailure` class and `TimedOut` return `AskDiscard`; the match has no wildcard arm. (U-47; covers FR-68, EC-26, EC-27)
- [ ] `flush_pump decision function` — given `(next_flush_deadline, now)` returns the timeout to arm (never negative, `None` when there is no deadline); after `Failed(ExternalChange)` and `Failed(Unrecoverable)` it never arms; `wait_clean` with the injected clock returns `Clean` on the first `Clean` poll, `Failed` on the first failure, `TimedOut` once the 2 s budget passes with a job in flight, and never calls a blocking function. (U-48; covers FR-15, FR-16, FR-67, EC-27, EC-30)
- [ ] `failure_text messages` — every variant of `StorageFailure`, `FlushState`, `SessionError`, `BoundaryRefusal` (titled and marked differ), `ChapterConflict` and `Reconciled` gives a non-empty, distinct message; none contains `/`, `\\`, `.toml`, `.md`, a UUID, an unreplaced `{`, an exclamation mark or a capital after the first word (sentence case); each `match` has no wildcard arm. (U-49; covers FR-66, FR-70, NFR-12, EC-12)
- [ ] `failure_text (catalog)` — every msgid produced by the module exists in `po/it.po` with a non-empty translation and in the template; plural messages use `ngettext` with Italian plural forms for 1 and 2 conflicts. (U-50; covers FR-70, NFR-09)
- [ ] `accelerators::validate` — the delivered table has no duplicate accelerator, no clash with a feature action accelerator, no clash with the text view bindings unless marked "intentional override"; a table with a duplicated `<Primary>b` returns an error that names both actions; `<Primary><Shift>u`, `<Primary>period` and `<Primary>semicolon` are rejected as reserved. (U-51; covers FR-59, EC-04)
- [ ] `accelerators table completeness` — every action of 5.1.11 has an accelerator or a menu entry, a label msgid, a scope and a shortcuts-dialog section; `<Primary><Shift>Up` and `<Primary><Shift>Down` are scoped to the BOOK pane; the list of actions equals the list the shortcuts dialog is built from. (U-52; covers FR-58, FR-59)
- [ ] `page_theme tokens` — the Paper profile values equal bible 4.1 (desk, sheet, ink, muted ink, ornament, edge) and the geometry equals 4.4 (720, 72, 70, 90); contrast of ink on sheet is at least 16:1, muted ink at least 5.5:1, ornament at least 5.8:1; the high-contrast profile gives `#ffffff`, `#000000`, muted equal to ink, edge 1 px ink. (U-53; covers FR-17, FR-25, FR-26, EC-46)
- [ ] `page_theme stylesheet` — the generated text scopes every rule to `.page-surface`, contains each token once, regenerates one zoom rule for 50 %, 100 % and 200 % and rejects 49 % and 201 %. (U-54; covers FR-25, FR-27, EC-45)
- [ ] `colour literal scan` — a test walks `src/` and fails on any `#rrggbb`, `rgb(`, `rgba(` or `hsl(` literal outside `page_theme.rs`, and fails on any in `style.rs` (chrome CSS); the test itself is proven by a fixture string that it rejects. (U-55; covers FR-25, FR-45)
- [ ] `sheet_geometry (lifted tests plus new)` — the spike tests pass unchanged; new: width below 768 gives `pad-x` 24 and a full-width sheet; the first sheet starts at `pad-top`; the inter-sheet space hangs on the previous chapter so an empty last chapter still has a sheet; sheets never overlap for 1,000 random height lists (fixed seed); zoom scales every figure by one factor; a zero-height chapter does not divide by zero. (U-56; covers FR-17, FR-18, FR-21, FR-22, EC-02, EC-44, EC-45)
- [ ] `format_tags mapping` — from a `ChapterLayout` the pure mapping returns tag spans: first-of-section paragraphs without indent, other body paragraphs with 2 em, flush 0, stanza lines with `type.poetry.inset` 2.5 em each side and no indent, scene break paragraph with 1.5 em spacing, `kept-inline` ranges, mark runs as bold/italic/underline/strike; values are read from `PageTheme`, not constants. (U-57; covers FR-23, FR-24, FR-28, FR-42, FR-43)
- [ ] `chapter_registry word counts` — applying a report recounts only the touched chapters (scan counter equals the number of touched chapters); the total equals the sum; a chapter removed by `diff` leaves the total consistent; an untitled chapter reports title `None`. (U-58; covers FR-13, FR-53, EC-48)
- [ ] `corner_status text and placement` — words use `ngettext` for 0, 1 and 2 (English and Italian); save states map `Clean` to "Saved", `Dirty` and `Flushing` to "Saving", `Failed` to "Not saved"; placement is desk with panes closed, pane footer with a pane open, header subtitle below 600 sp; a save error announces at once, counts only on request. (U-59; covers FR-52, FR-56, EC-44)
- [ ] `chrome_dimming state machine` — with the injected clock typing for 1.5 s enters `CornerStatus/dimmed` (opacity 0.55), pointer motion, chrome focus or a shortcut restores 1.0 at once; with high contrast on, or animations disabled, the dim is never entered or is instant; the banner is never dimmed. (U-60; covers FR-55, EC-46, EC-47)
- [ ] `caret_memory snapshot and restore` — a snapshot of caret, selection and scroll resolved through the registry restores the same chapter and offset after an excursion; when a chapter before the caret was deleted the offset is adjusted by the report; when the caret chapter is gone the caret goes to the start of the nearest following chapter; an offset past the chapter end is clamped to the end. (U-61; covers FR-50, FR-57, EC-51)
- [ ] `go_to matching` — case-insensitive and accent-insensitive match on titles: with chapters "Arrival" and "Aftermath" the query `af` returns only Aftermath, `a` returns both in book order; matched letters are returned as ranges for bold; an empty query lists all chapters in order; an untitled chapter is listed as "Untitled chapter" (translated); no match returns an empty list; titles with `È🌱` do not panic. (U-62; covers FR-54, EC-06)
- [ ] `main argument parsing` — `--library-dir DIR` accepts a path that does not exist whose parent exists; rejects an existing directory, a path whose final component is a symlink, a relative path, a missing parent and an empty value, each with a usage message and exit code 1; the rejection happens before any filesystem write (checked with a read-only parent); `--measure-editor` without the `fixture` feature is an unknown option. (U-63; covers FR-72, FR-73, EC-29)
- [ ] `rename title validation (application side)` — trimmed text is passed on; blank after trimming becomes `None`; a control character shows `InvalidTitle` wording under the entry and keeps the popover open; the 200-character title is accepted and passed unchanged. (U-64; covers FR-29, EC-23, EC-42)
- [ ] `ConsistencyStats and verify_full decision` — a debug configuration returns "compare full text" after every edit; a release configuration returns "compare lengths" per edit and "compare full text" only for structural event, deactivation and before closing flush; a mismatch increments the refill counter and returns "refill". (U-65; covers FR-12, EC-21)
- [ ] `boundary routing` — a deletion range that is exactly one separator maps to `BoundaryKey(Backspace)` or `BoundaryKey(Delete)` by caret side; a range covering a separator plus text maps to the cross-chapter row; a one-chapter book never produces a boundary key. (U-66; covers FR-05, FR-07, EC-07)
- [ ] `BoundaryOutcome wording` — `Refused(Titled)` and `Refused(MarkedSection)` map to different non-empty messages; a successful join produces no message. (U-67; covers FR-08, EC-12, EC-13)
- [ ] `keyboard_smoke.py report vocabulary` — the Python unit tests (run in CI after this milestone) accept every `Action(name)` of 5.1.11, reject an unknown name, and check that `FOCUS_NAMES` contains every new report name. (U-68; covers FR-58, FR-79)

**Build and packaging contracts (Python, `tests/`)**

- [ ] `tests/test_flatpak.py` — the pinned build commands are `cargo build --frozen --release` and `sh data/install.sh target/release/stesura /app`; mutation tests that must be rejected: a debug build, `--features fixture`, a changed binary path, a removed `--frozen`; permissions unchanged. (U-69; covers FR-76, NFR-11)
- [ ] `tests/test_packaging.py` — requires the root-crate counted floor, the keyboard-script unit-test step, the release-profile smoke step and the core floor 873; mutations lowering any floor, deleting a step or making a step `continue-on-error` are rejected; `ignored` must be 0 for both crates. (U-70; covers FR-79, FR-76)
- [ ] `Cargo.toml release profile` — the profile has `opt-level = 3`, `debug = false`, `lto = "thin"`, `codegen-units = 1`, `panic = "unwind"` exactly as 5.2 states; a mutation that changes any value, or removes the profile, is rejected by the contract test. (U-71; covers FR-76, NFR-11)

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

Integration here means more than one module together with real storage or a real GTK main loop. L1 bullets run in `cargo test -p stesura-core`; S-scenarios are the `--smoke` run under Xvfb, each printing one golden line after its assertions (the lines of 5.1.12 plus the proposed ones in OQ-M6-QA-02); the rest are Python contracts and measurement steps. Every bullet has a success and an error scenario in its text.

**Core integration (in-crate tests over a real `Library` in a temporary directory, deterministic, no GTK)**

- [ ] `EditingSession + SpanMap + ChapterLayout over a 3-chapter library` — success: 200 typing, deletion and paste-shaped replacements, 20 structural commands and their Undo and Redo; after each step `SpanMap` equals a fresh map, `chapter_layout(id).text` equals the projection span, and `count_words` totals match a full recount. Error: an edit that crosses an unknown block returns `ProtectedContent` and leaves map, layout and history unchanged. (I-01; covers FR-13, FR-53, EC-09, EC-21)
- [ ] `Format, flush, close, reopen` — success: bold, italic, underline, strike, flush and poetry applied across two chapters, then `flush_and_wait`, `close`, `Library::load`: marks, styles and text equal the model before; the chapter files match the Markdown of the model (`docs/FILE-FORMAT.md`). Error: formatting that is refused (`ProtectedContent`) leaves the file bytes unchanged after a flush. (I-02; covers FR-44, FR-28)
- [ ] `User-action fold then flush` — success: a typed-over selection folded into one entry is flushed once and the file holds the final text; Undo then flush restores the earlier text on disk. Error: `end_user_action(Abandon)` followed by a flush writes nothing for the abandoned edits. (I-03; covers FR-05, FR-06, FR-09, EC-11)
- [ ] `Structural barrier failure` — success: `execute(Rename)`, `Split`, `Reorder`, `Delete` and `join_at_boundary` with a healthy store each add exactly one history entry. Error (fault injected into the barrier flush): each returns `SessionError::Storage`, memory, registry and history are unchanged, no retry starts, and the next `flush_state` reads `Failed`; a structural Undo behaves the same. (I-04; covers FR-31, FR-34, FR-35, FR-36, FR-37, FR-11, EC-13, EC-14, EC-31)
- [ ] `Join refusal after the barrier` — a join whose absorbed chapter gains a section identity at the barrier returns `Refused(MarkedSection)` with the text durable on disk and nothing else changed; a join over a titled chapter returns `Refused(Titled)` without a barrier. (I-05; covers FR-07, FR-08, EC-12, EC-13)
- [ ] `Storage failure classes through the session` — for each injected `StorageFailure` class (retryable, `ExternalChange`, `Unrecoverable`, partial publish recovered): the state the session reports, edits still accepted in memory, `request_flush` and `poll` behaviour, and no automatic retry after the two suspending classes on the injected clock (10 minutes). (I-06; covers FR-60, FR-61, FR-62, FR-67, NFR-06, EC-15, EC-18, EC-19)
- [ ] `reconcile outcomes` — success: after an external change, `reconcile` (keep mine and reload-and-reapply) leaves empty history, the projection equals the text of the chosen resolution, and conflicts are returned as `ChapterConflict` values. Error: a second external change during reconcile and a damaged conflicts area return an error with prose, history and projection unchanged. (I-07; covers FR-64, EC-16, EC-17)
- [ ] `retry_recovery` — success after the cause is removed returns `Clean` and the session is usable; failure keeps `requires_reopen` and the manuscript text readable and complete for `Copy all text`. (I-08; covers FR-65, EC-18, EC-20)
- [ ] `Open with unknown content` — a book whose chapter holds an unknown block and an unknown inline opens; the layout reports `Kept` and `kept_inlines`; edits that overlap them are refused; after a flush the file bytes of that content are identical. (I-09; covers FR-28, EC-43, OQ-M6-04)
- [ ] `Book lock and invalid book` — a second `Library::load` of a locked book fails with the translated lock error and the first session is unaffected; a book with a pending intent opens only after `recover_pending`. (I-10; covers FR-01, EC-28, EC-41)
- [ ] `Fixture generator through the public API` — the `long_book` example output opens through `Library`, has 100 chapters, a title on each except an untitled one, an empty middle chapter and an empty last chapter, Unicode text, and about 150,000 words (within 1 %). (I-11; covers FR-74)

**Application scenarios under GTK (the `--smoke` run, `xvfb-run -a dbus-run-session`, one golden line per scenario printed after its assertions, an assertion failure aborts the run)**

- [ ] `S1 open three chapters (golden line 1)` — success: a three-chapter library opened through the shelf path: buffer text equals `project().text`, chapters appear in manifest order, `.page-surface` carries the Manuscript page default state, `Workspace` holds no `OpenedBook` (type check by compilation), the `ChapterRegistry` spans equal a fresh `SpanMap`. Error: a book with a pending intent shows the recovery prompt and creates no session; a second damaged book does not block a healthy one. (I-12; covers FR-01, FR-13, FR-71, EC-28)
- [ ] `S2 input path (golden line 2)` — success: through real GTK input (IM context commit for typing, the view's cut, copy and paste signals, the delete and backspace key bindings, and a drag-and-drop replay for the drag case) in the sequence typing, cut, paste (CRLF text), drag, delete, IME commit, Undo, Redo: after each step the buffer equals the projection, `buffer.enable_undo` is false, each Undo is one session history step, the history never exceeds 50, `replace` is called, and the whole-book projection counter stays 0 during typing. Error: a paste of only NUL makes no session call and no history entry (EC-08); a refused edit (unknown inline) leaves buffer, caret, selection and history unchanged and shows one toast; typing over a selection whose delete is refused types nothing. (I-13; covers FR-02, FR-03, FR-04, FR-05, FR-06, FR-09, FR-10, FR-11, FR-12, FR-14, NFR-05, EC-04, EC-08, EC-09, EC-10, EC-11, EC-32, EC-35, EC-37)
- [ ] `S3 cross-chapter selection and boundary (golden line 3)` — success: a selection from chapter 1 to chapter 3 deleted, cut, typed over and pasted over: only the selection leaves, titles and the chapter count stay, chapter 2 may be empty, buffer equals projection, Undo restores. Backspace at the start of an untitled chapter and Delete at the end of the previous one both merge as one Undo step through an idle callback after the emission. Error: Backspace at a titled chapter and Delete before a marked section change nothing and show the distinct refusal toasts; one-chapter book gives no key effect; a drop onto the dragged selection records nothing. (I-14; covers FR-05, FR-07, FR-08, FR-37, EC-07, EC-12, EC-13, EC-33, EC-34, EC-37)
- [ ] `S4 structure with Undo (golden line 4)` — success: new chapter, move up and down, split at the caret, merge with previous, rename (popover) and delete (toast with Undo) each add one history entry, update registry, BOOK rows, heads and sheets, restore the caret, and Undo reverts each; 20 repeated Ctrl+Z over structural entries keep buffer equal projection after every dispatch. Error: a failing barrier flush for each command changes nothing and shows the banner; refused merge, split inside an unknown inline, delete of the only chapter (insensitive), a blank, a padded and a control-character title behave as EC-23 and EC-24; the delete toast is dismissed by the next typed character. (I-15; covers FR-29, FR-31, FR-32, FR-33, FR-34, FR-35, FR-36, FR-37, EC-07, EC-14, EC-23, EC-24, EC-38, EC-39)
- [ ] `S5 formatting and Enter gestures (golden line 5)` — success: Ctrl+B, Ctrl+I, Ctrl+U, strike, flush and poetry through actions; the tags follow the layout; each is one Undo step; Enter once, twice, three times gives paragraph, scene break, new chapter, and three Undos return through EC-50. Error: Ctrl+B with no selection records nothing (EC-05); Enter, arrow, Enter and Enter, paste, Enter only make paragraphs; poetry on an empty paragraph shows the toast; a third Enter whose barrier fails leaves the scene break and shows the banner; Enter during a preedit does not count. (I-16; covers FR-38, FR-39, FR-40, FR-41, FR-42, FR-43, FR-44, EC-05, EC-22, EC-25, EC-36, EC-49, EC-50)
- [ ] `S6 save failure (golden line 6, fixture-gated fault injection, never in the Flatpak)` — success: an injected retryable failure after typing shows the `AdwBanner` with no change of focus, the 250 typed characters stay in buffer and session, 50 more are accepted, Undo works, fixing the fault and pressing "Try again" clears the banner because the state is `Clean`; `ExternalChange` shows the two actions and nothing runs for 10 minutes of injected time; "Keep my text" and "Load the file and reapply my edits" each reconcile; `Unrecoverable` shows copy and reopen, Copy puts the whole projection on the clipboard, Reopen opens a new editor on the same id. Error: a failing reconcile and a failing retry_recovery keep the banner and the prose; the clipboard write failure shows the toast; closing with the banner up shows the `AdwAlertDialog` with Cancel default; Close without saving drops the editor with no further write; a timed-out closing flush keeps the window. (I-17; covers FR-60, FR-61, FR-62, FR-63, FR-64, FR-65, FR-66, FR-67, FR-68, FR-69, NFR-06, NFR-08, EC-14, EC-15, EC-16, EC-17, EC-18, EC-19, EC-20, EC-26, EC-27)
- [ ] `S7 partial publish recovered (fixture golden line)` — success: with the fixture feature, a partial publish is injected, the session recovers and the text is kept, and the added golden line prints; error: the same run without recovery shows `Unrecoverable`. (I-18; covers FR-60, FR-78, NFR-06)
- [ ] `S8 sheets, heads, typography, zoom, theme [proposed golden lines, OQ-M6-QA-02]` — success: on the 100-chapter fixture in a software-rendered (cairo) production harness: for scroll top to bottom, resize 600 to 1400 px, zoom 50 to 200 %, edits at chapter boundaries and at an empty chapter, every drawn sheet rectangle equals the pixel-oracle expectation of its first and last line, no jump, no overlap (A-SCROLL, A-RESIZE, A-ZOOM, A-BOUNDARY, A-EMPTY-TRAILING); the head sits `pad-top` plus 4 em below the first sheet top; typography values match the tokens; the high-contrast switch reloads the theme without a buffer change. Error: a 200-character title wraps and pushes the text down without overlap; a kept block is focusable and edits are refused; the idle-redraw counter is 0 over 2 s; `add_tick_callback` appears nowhere in `src/`. (I-19; covers FR-17, FR-18, FR-19, FR-20, FR-21, FR-22, FR-23, FR-24, FR-25, FR-26, FR-27, FR-28, NFR-02, EC-02, EC-03, EC-42, EC-43, EC-45, EC-46)
- [ ] `S9 window chrome and panes [proposed golden line, OQ-M6-QA-02]` — success: header zones, BOOK and MARGIN panes, F9 and Shift+F9, F6 order with closed panes skipped, Ctrl+Page Up and Down, Ctrl+L, corner status placement, dimming after 1.5 s, breakpoints at 720 and 600 sp, caret return after each excursion (menu, dialog, pane, popover, deleted chapter before the caret), caret restore after library return. Error: Go to with no match, Esc from an overlaid pane, Ctrl+Page Up at the first chapter, excursion that changes the document, and a dimmed window with high contrast. (I-20; covers FR-45, FR-46, FR-47, FR-48, FR-49, FR-50, FR-51, FR-52, FR-54, FR-55, FR-56, FR-57, EC-06, EC-44, EC-47, EC-51)
- [ ] `S10 accessibility tree readback [proposed golden line, OQ-M6-QA-02]` — success: with vsync on, AT-SPI shows the text view and one level-1 heading per titled chapter in manifest order; the banner announces through its live region; an untitled chapter exposes no empty heading and is reachable in the BOOK pane as "Chapter N". Error: if a node is missing the scenario fails (never skipped). Only structure is asserted; audible output and Orca behaviour are owner check 1. (I-21; covers FR-30, FR-69, NFR-07, EC-03, EC-52)
- [ ] `S11 library, create book and re-entrancy` — success: create "Prova" and a Unicode title through the shelf: one empty untitled chapter opens, caret on its empty line, BOOK shows one row, the book is listed after Back to Library; the editing actions are insensitive as EC-01 states. Error: an empty title is refused; stale idle callbacks queued before close do nothing (`Weak` fails, EC-33); an Undo applied inside the handler re-entrancy test makes no session call and raises no `BorrowMutError`. (I-22; covers FR-14, FR-71, EC-01, EC-32, EC-33)
- [ ] `S12 shortcuts and actions` — success: every action of 5.1.11 is present in the application action map, has the accelerator of the table, and appears in the `AdwShortcutsDialog` (no Notes, Outline, Darlings, Find or spell action listed); `Ctrl+Z` reaches `win.undo` before the text view's `text.undo`. Error: `win.undo` insensitive when nothing to undo and the key does nothing (EC-04); the dialog falls back to `GtkShortcutsWindow` only if `AdwShortcutsDialog` is absent, recorded (OQ-M6-32). (I-23; covers FR-02, FR-58, FR-59, NFR-13, EC-04)

**Keyboard smoke (`tests/keyboard_smoke.py`, real xdotool key events, 60 s budget, run twice)**

- [ ] `Actions by keyboard alone` — success: without pointer events every action of 5.1.11 takes effect (report line `Action(name)`), the F6 order matches bible 6.1, and the run finishes within 60 s twice. Error: a key that clashes with the text view (Shift+Ctrl+Up on the page) keeps GTK paragraph selection and does not move a chapter; Ctrl+Z with nothing to undo does nothing. (I-24; covers FR-58, FR-59, FR-48, FR-49, FR-32, EC-04)
- [ ] `Typing through xdotool` — success: bounded xdotool typing of `Hello 漢é` into chapter 2, then Ctrl+Z: the buffer equals the projection (read from the report). Error: an Enter pressed three times with 100 ms gaps makes a chapter; the same with a 2 s pause makes paragraphs. (I-25; covers FR-03, FR-38, FR-39, FR-40, FR-41, EC-49)
- [ ] `Italian locale smoke` — success: `LANGUAGE=it` run prints the new strings in Italian: banner, toasts, pane headings, status plurals. Error: a msgid missing from `po/it.po` fails `tests/test_catalogs.py` and the smoke. (I-26; covers FR-70, NFR-09)

**Packaging, CI and documentation contracts**

- [ ] `application.yml gates` — success: the workflow runs the release-profile smoke, the root-crate counted test floor, `ignored == 0` for both crates, the keyboard-script unit tests, the long-book generator twice with a hash comparison, and uploads the fixture artifact; the path filter still triggers for `src/**`, `crates/**`, `tests/**`. Error: contract mutations (step removed, floor lowered, `continue-on-error`) are rejected. (I-27; covers FR-76, FR-78, FR-79, FR-74, NFR-10)
- [ ] `Flatpak workflow on the exact SHA` — success: the run for the draft PR head SHA builds offline with the release profile, passes the sandbox smoke in English and Italian, uploads `stesura-development-flatpak`; the manifest has no `--features`. Error: a cancelled, skipped or pending run is recorded as not evidence; dispatch is not performed (not authorized). (I-28; covers FR-76, NFR-11)
- [ ] `Library isolation trace` — success: the release binary run under `strace -f -e trace=file` (or an inotify watch on `$HOME`) with a synthetic home creates, edits and closes a book: every path written lies under `<XDG data dir>/stesura-development/library`. Error: `--library-dir` with a relative path, a symlink and an existing directory writes nothing. (I-29; covers FR-72, FR-73, NFR-12, EC-29)
- [ ] `Feature graph` — success: `tests/test_features.py` shows `fixture` and the generator absent from the shipped feature set; `--measure-editor` is an unknown option in a build without it. Error: a mutation that adds `fixture` to the default features is rejected. (I-30; covers FR-74, FR-80, NFR-11)
- [ ] `Catalog gate` — success: `tests/test_catalogs.py` passes with every new msgid in the template and in Italian; the one-chapter msgid is in no `po/` file. Error: a hardcoded user-visible string in a new module fails the gate. (I-31; covers FR-75, FR-70, NFR-09)
- [ ] `Documentation contracts` — a Python test reads `README.md`, `docs/testing/install-test-build.md` and `docs/testing/owner-check-1.md`: the install steps name only commands that exist in the repository, the text contains "development, not release", the checklist has a step, expected result and result field for each MC-03 item plus the version fields (GNOME, Wayland, IBus, Orca, GTK, libadwaita), every result field is empty, and no sentence claims Orca, IME or Wayland acceptance. (I-32; covers FR-77, FR-81, FR-82)
- [ ] `Runtime widget availability` — at startup of the smoke the types `AdwBanner`, `AdwOverlaySplitView`, `AdwBreakpoint`, `AdwAlertDialog` and `AdwShortcutsDialog` resolve in the container and in the Flatpak sandbox smoke; the result and the libadwaita version are printed to the CI log, not to the golden output. (I-33; covers NFR-13)

**Measurements (ordinary tests or CI commands, never `#[ignore]`; CI requires ignored == 0)**

- [ ] `Core edit-path cost test` — an ordinary core test builds the 150,000-word fixture in a temp directory and runs 2,000 `replace` plus `SpanMap::apply` plus `chapter_layout` plus word-recount steps at book start, middle and end. It always asserts the structural property (no whole-book projection, spans touched per edit at most 2, recounted chapters at most 2); it asserts p95 below 10 ms only when the environment variable `STESURA_ENFORCE_TIMING=1` is set (the name is [ASSUMED], OQ-M6-QA-04) and otherwise prints the figures. (I-34; covers FR-03, FR-53, NFR-01, NFR-02)
- [ ] ``--measure-editor` command step` — a CI step runs the `fixture` build of `--measure-editor` under xvfb on a copy of the fixture, uploads the report, and fails only when `STESURA_ENFORCE_TIMING=1`; with no display it writes "not measured" and the reason; the report lists hardware, toolchain, profile, flags, fixture hash and the p50, p95 and maximum figures of 5.1.12. (I-35; covers FR-80, NFR-01, NFR-02, NFR-03, NFR-04, OQ-M6-21)
- [ ] `No disk or blocking call while typing` — during a 200-character typing run on the fixture: disk-operation counter 0 on the main thread, `flush_and_wait` counter 0; at close, library return and a structural barrier the counter is 1 each. (I-36; covers FR-16, NFR-01, EC-31)
- [ ] `Idle redraw and tick` — idle-redraw counter is 0 over 2 s without input; a grep gate over `src/` finds no `add_tick_callback`. (I-37; covers FR-19, NFR-02)
- [ ] `Open and close budget` — open time to editable surface and closing-flush time are recorded for the fixture with 20 s of unflushed typing; thresholds (5 s and 2 s at p95) apply only under the enforce switch; the blocking wait is bounded by the pump budget in every case. (I-38; covers NFR-03, FR-16, EC-27)

**Core integration (in-crate tests over a real `Library` in a temporary directory, deterministic, no GTK)**

- [ ] `External change while the book is open and clean` — success: a chapter file changed by another process while the session is clean is not detected until the next write (no file watching, EC-40); the following edit and flush then report `Failed(ExternalChange)`. Error: the session text is never overwritten silently (the file keeps the external bytes until the author chooses an action). (I-39; covers FR-64, EC-40)

**Application scenarios under GTK (the `--smoke` run, `xvfb-run -a dbus-run-session`, one golden line per scenario printed after its assertions, an assertion failure aborts the run)**

- [ ] `S13 five-minute typing with autosave and no interruption` — success: typing driven for 5 minutes of injected-clock time (about 6,000 characters, pauses every few words, autosave cycles completing) records 0 dialogs, 0 toasts, 0 banners, 0 focus-widget changes and `Clean` after the last flush. Error: the same run with one injected retryable failure shows only the banner (no dialog, no toast) and the focus widget is unchanged. (I-40; covers FR-15, FR-16, FR-69, NFR-08, EC-19, EC-30)

**Coverage maps (generated from the ids above; every row must name at least one test)**

Edge cases of 6.1 (EC-nn) to tests, and the FR rows that exercise them in 7.3 are the same ids:

| Edge case | Tests |
|-----------|-------|
| EC-01 | U-01, I-22 |
| EC-02 | U-01, U-03, U-56, I-19 |
| EC-03 | I-19, I-21 |
| EC-04 | U-51, I-13, I-23, I-24 |
| EC-05 | U-26, I-16 |
| EC-06 | U-62, I-20 |
| EC-07 | U-66, I-14, I-15 |
| EC-08 | U-42, I-13 |
| EC-09 | U-26, I-01, I-13 |
| EC-10 | U-43, U-44, I-13 |
| EC-11 | U-19, U-44, I-03, I-13 |
| EC-12 | U-49, U-67, I-05, I-14 |
| EC-13 | U-67, I-04, I-05, I-14 |
| EC-14 | I-04, I-15, I-17 |
| EC-15 | U-36, U-38, U-46, I-06, I-17 |
| EC-16 | I-07, I-17 |
| EC-17 | I-07, I-17 |
| EC-18 | I-06, I-08, I-17 |
| EC-19 | U-36, U-37, U-46, I-06, I-17, I-40 |
| EC-20 | I-08, I-17 |
| EC-21 | U-08, U-12, U-65, I-01 |
| EC-22 | U-29, I-16 |
| EC-23 | U-64, I-15 |
| EC-24 | I-15 |
| EC-25 | U-31, U-34, I-16 |
| EC-26 | U-47, I-17 |
| EC-27 | U-47, U-48, I-17, I-38 |
| EC-28 | I-10, I-12 |
| EC-29 | U-63, I-29 |
| EC-30 | U-48, I-40 |
| EC-31 | I-04, I-36 |
| EC-32 | U-43, I-13, I-22 |
| EC-33 | I-14, I-22 |
| EC-34 | I-14 |
| EC-35 | I-13 |
| EC-36 | U-41, I-16 |
| EC-37 | U-20, U-22, I-13, I-14 |
| EC-38 | I-15 |
| EC-39 | I-15 |
| EC-40 | I-39 |
| EC-41 | I-10 |
| EC-42 | U-64, I-19 |
| EC-43 | U-12, I-09, I-19 |
| EC-44 | U-56, U-59, I-20 |
| EC-45 | U-54, U-56, I-19 |
| EC-46 | U-53, U-60, I-19 |
| EC-47 | U-60, I-20 |
| EC-48 | U-14, U-15, U-58 |
| EC-49 | U-32, U-39, U-40, I-16, I-25 |
| EC-50 | U-33, I-16 |
| EC-51 | U-61, I-20 |
| EC-52 | I-21 |

Non-functional requirements to their verification:

| NFR | Verified by |
|-----|-------------|
| NFR-01 | I-34, I-35, I-36 |
| NFR-02 | I-19, I-34, I-35, I-37 |
| NFR-03 | I-35, I-38 |
| NFR-04 | I-35 |
| NFR-05 | U-09, I-13 |
| NFR-06 | U-38, U-45, I-06, I-17, I-18 |
| NFR-07 | I-21 |
| NFR-08 | I-17, I-40 |
| NFR-09 | U-50, I-26, I-31 |
| NFR-10 | I-27 |
| NFR-11 | U-69, U-71, I-28, I-30 |
| NFR-12 | U-49, I-29 |
| NFR-13 | I-23, I-33 |

NFR verification approach in one line each: NFR-01 to NFR-04 by the L6 measurement (recorded figures, thresholds enforced only under the switch, hardware and flags written beside them); NFR-05 by S2, S3, S6 and the model tests; NFR-06 by the banner and close-guard unit tests plus S6; NFR-07 by S8, S10, the keyboard smoke and the owner checklist (Orca, 200 % scale, high contrast on real GNOME are not claimed from Xvfb); NFR-08 by S6 with the focus and dialog counters and the 5-minute typing smoke; NFR-09 by the catalog gate and the Italian smoke; NFR-10 by the CI gates and the complexity report per changed file; NFR-11 by the Flatpak workflow on the exact SHA; NFR-12 by the isolation trace and the wording tests; NFR-13 by the runtime widget availability check.


### 7.3 Acceptance tests

<!-- OWNER: sp-pm (initial draft), sp-qa (enrichment).
     Map each FR to at least one acceptance test.
     "Existing tests affected" lists tests that must break or be updated
     because the FR changes existing behaviour. Leave blank for net-new behaviour.

     UI-visible FRs: every FR that produces, modifies, or controls a user-visible
     surface (component, screen, state, motion, layout, copy that appears on
     screen) MUST have at least one acceptance test row whose Then clause asserts
     compliance with ${docs-root}/canon/ui-design-bible.md — e.g. "Then the empty
     state renders the EmptyState component in its `idle` variant per canon
     §components.EmptyState". Use canon vocabulary (component names, state IDs,
     token IDs) rather than generic prose. sp-qa enforces this in its
     UI-compliance coverage step. If the canon file is absent, sp-qa surfaces
     the canon-absent notice instead and tests fall back to feature-intrinsic
     assertions. -->

Canon present: `docs/canon/ui-design-bible.md` is read (sections 4, 6.1 to 6.4, 6.8, 8, 9). Rows that assert canon compliance use its component names, token IDs and states; `CANON GAP` rows are marked and listed in section 8. Owner check 1 (MC-03) is an owner-run checklist (FR-81), not an automated test: no row below claims Orca, IBus or real Wayland behaviour. Xvfb runs prove structure and timing only.

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | A synthetic book of 3 chapters in the isolated library | The author opens it from the bookshelf | The buffer text equals `session.manuscript().project().text`, the chapters appear in manifest order on the editing surface of `.page-surface` (bible §6.4 'Default' state), and `Workspace` holds no `OpenedBook`. | `smoke/recovery.rs`, `smoke/failure.rs` (read `current...manifest.book.id`) |
| FR-01 | A book with a pending intent, and a second damaged book, in the library | The author opens the first book, then another healthy book | Recovery is offered before any session exists, no edit is possible until `recover_pending` succeeds, and the damaged book does not prevent the healthy book from opening. |  |
| FR-02 | A book open with text typed in chapter 2 | The author presses Ctrl+Z | The session's `undo()` runs once, the buffer equals the projection afterwards, `buffer.enable_undo` is false, and the text view's own `text.undo` did not fire. | `editor_view.rs` `manuscript_view()` (enables undo) |
| FR-02 | A book just opened, with nothing to undo | The author presses Ctrl+Z and Shift+Ctrl+Z | `can_undo` and `can_redo` are false, both actions are insensitive, the buffer and caret are unchanged and no message appears. |  |
| FR-03 | An empty chapter and the injected test clock | Eleven characters of 'Hello world' are typed with no pause above the grouping gap | The session holds the groups the core policy defines for that input (not eleven entries), and one Ctrl+Z removes only the last group. |  |
| FR-03 | Sixty typed words with the clock advanced past the pause threshold between words | The author then presses Ctrl+Z once per group | The history never exceeds 50 grouped entries, the oldest entries drop off, and the buffer equals the projection after every Undo. |  |
| FR-04 | A clipboard text 'a\r\nb' and a caret inside a paragraph | The author presses Ctrl+V | The buffer shows 'a', a paragraph break, 'b', the edit is recorded with source Paste, and one Ctrl+Z removes it. |  |
| FR-04 | A clipboard text containing NUL and U+FFFC around 'abc' | The author pastes it, then pastes text the session refuses | 'abc' is inserted without the removed characters; for the refused text the buffer is unchanged and a non-modal translated notification appears, never a silent drop. |  |
| FR-05 | A selection from the middle of chapter 1 to the middle of chapter 3 | The author presses Delete, then Ctrl+Z | Only the selected text is removed, chapters 1, 2 and 3 keep their titles and order (chapter 2 may be empty), buffer equals projection, and Undo restores the removed text. |  |
| FR-05 | The same selection, replaced by a cut (Ctrl+X) and by typing 'x', and a paste that crosses a boundary | Each input path runs in turn | After each path buffer equals projection, no chapter separator is deleted from the buffer, and the clipboard holds the cut text. |  |
| FR-06 | Selected text in chapter 1 and a drop point in chapter 3 | The author drops it | The text leaves chapter 1 and appears at the drop point, buffer equals projection, and one Ctrl+Z restores both places. |  |
| FR-06 | A drag that drops onto its own selection and a drop onto a chapter separator position | Each drop runs | Neither loses text or alters a boundary; the history gains no entry for a no-op drop (`EditOutcome::Unchanged`). |  |
| FR-07 | Chapter 2 untitled and the caret at its first position | The author presses Backspace, then Ctrl+Z | Chapters 1 and 2 become one chapter, the caret sits at the join, the buffer equals the projection, and one Undo restores both chapters with their text and the caret. |  |
| FR-07 | The caret at the end of chapter 1, and a selection exactly covering the separator | The author presses Delete, then Backspace | Both paths route to `join_at_boundary` after the signal emission (not from inside it); the buffer never contains a deleted separator and no panic or `BorrowMutError` occurs. |  |
| FR-08 | Chapter 2 has a title and the caret is at its first position | The author presses Backspace | Nothing in the buffer or history changes, an `AdwToast` without Undo shows the 'titled chapter' wording, it is announced through a polite live region, and focus stays in the text. (CANON GAP: bible §6.8 has no refused-action pattern; see OQ-M6-14.) |  |
| FR-08 | Chapter 2 starts with a marked section | The author presses Delete at the end of chapter 1 | The 'marked section' wording (different from the titled one) appears, no dialog opens, and the `BoundaryRefusal` match has no wildcard arm (test over all variants). |  |
| FR-09 | An edit that the session refuses (protected content or unsupported text, injected by a test hook) | The edit signal fires | The buffer equals the projection again before the next input, the previous selection is restored, and a toast with variant-only wording appears (no `ActionError` developer text, per the no-developer-text test). The notification is an `AdwToast` (bible §6.8 reversible/short feedback), never a dialog. | `smoke/projected_group.rs` 'divergence rejected' |
| FR-09 | A refused edit while the caret is in chapter 3 near the bottom of the view | The rollback runs | The scroll position and caret are unchanged, undo history is unchanged, and no flush is scheduled for the refused edit. |  |
| FR-10 | An input-method context driven by the test with preedit 'ni' in chapter 2 | The preedit is shown, then cancelled | The buffer text and the session are unchanged during and after the preedit, and no history entry exists. |  |
| FR-10 | A preedit committed as 'に' with a selection spanning chapters 1 and 2 | The commit arrives | The selected text is replaced by 'に' under the cross-chapter rule, buffer equals projection, one Ctrl+Z restores it. Real IBus composition is an owner-run item (MC-03), not an automated claim. |  |
| FR-11 | A script of 60 grouped actions mixing typing, paste, split, merge and rename | Ctrl+Z is pressed until nothing is left to undo, then Shift+Ctrl+Z until nothing is left to redo | Exactly the 50 most recent groups are undone and redone, the buffer equals the projection after each step, the caret sits at the step's place, and that place is visible. |  |
| FR-11 | An Undo of a structural entry whose barrier flush fails with `SessionError::Storage` | The author presses Ctrl+Z | History and buffer are unchanged, the save-failure banner appears (FR-60), and no text is lost. |  |
| FR-12 | A debug build and a release-profile build, each running the full input-path smoke | Every scenario completes | Buffer equals projection after every scenario in both builds; the release build performs no full-text comparison per keystroke (counted by the test hook). |  |
| FR-12 | A release build with a divergence injected by the test hook | The next structural event or window deactivation occurs | The divergence is detected, the buffer is rebuilt from the projection without loss of session text, and a notification appears. |  |
| FR-13 | GTK-free unit tests with report sequences: insert, delete across chapters, merge, split, delete chapter, reorder, Undo of each | `apply_report` runs in order | Resulting spans equal the spans of a fresh projection for each sequence, and span lengths sum to the projection length. |  |
| FR-13 | A report with `structure_changed == true` | The view applies it | The registry is rebuilt from the projection and keyed by UUID; no parallel index-keyed vector exists for marks, labels or guard copies (checked in review and by the structure-change tests). |  |
| FR-14 | A history step applied to the buffer | The `changed`, `insert-text` and `delete-range` handlers fire during the apply | `session.replace*` is not called by the handlers (counter is 0) and the flush state is unchanged by the apply itself. |  |
| FR-14 | A handler that tries to re-enter the editor while an Undo is being applied | The re-entrant call occurs | No `BorrowMutError` or panic occurs, the re-entrant edit is ignored or deferred, and the buffer equals the projection. |  |
| FR-15 | An edit with the injected clock | Time advances to the deadline, then the job completes | `poll` runs at the deadline, the corner status goes from 'Saving' to 'Saved' on `Clean`, and the timer stops when `next_flush_deadline` is `None`. |  |
| FR-15 | A flush that ends in `ExternalChange` | The deadline passes | No timer is re-armed and no retry is made automatically; the banner offers the explicit actions (FR-64). |  |
| FR-16 | Unflushed typing and a window that loses focus | The window is deactivated | A flush starts without blocking input and the corner status shows 'Saving' then 'Saved'. |  |
| FR-16 | A typing session of 200 characters on the 150,000-word fixture | Typing proceeds | `flush_and_wait` is called 0 times while typing (counted), and is called once for each of close, library return and structural barrier in their scenarios. |  |
| FR-17 | A book of 3 chapters in a 1000 px window with Paper profile | The window is shown | Three `page.sheet` rectangles of 720 px width appear on `page.desk`, each with `page.sheet-edge` (Paper: shadow 0 4px 30px rgb(0 0 0 / .45)), text inset by `page.pad-x`, and the sheet rectangle equals `sheet_rect` unit-test values. |  |
| FR-17 | A window narrower than 768 px | The window is resized from 1000 px to 600 px | The sheet fills the window and `page.pad-x` becomes 24 px, with no horizontal scrolling and no text clipped. |  |
| FR-18 | The synthetic 100-chapter fixture with an empty chapter in the middle and an empty last chapter | The production harness scrolls top to bottom, resizes between 600 and 1400 px, zooms 50 to 200 %, and edits at chapter boundaries | Every drawn sheet rectangle equals the pixel-oracle expectation for its chapter's first and last line in every step, with no jump and no overlap of adjacent sheets (spike criteria A-SCROLL, A-RESIZE, A-ZOOM, A-BOUNDARY, A-EMPTY-TRAILING re-run against the session). |  |
| FR-18 | A chapter's last line typed to wrap onto a new line at a sheet bottom | Typing continues | The sheet bottom follows the new last line within the same frame and `page.pad-bottom` is preserved (bible §4.4). |  |
| FR-19 | The production source tree | A grep for `add_tick_callback` over `src/` | No match remains in the editor modules, and the frame clock is idle when the author is not scrolling or editing (idle-redraw counter is 0 over 2 s). |  |
| FR-19 | The editor under Xvfb with vsync on (no `GDK_DEBUG=no-vsync`) | The AT-SPI readback runs | The text view and the chapter title headings appear in the accessibility tree; a failure is reported as failure, not skipped. |  |
| FR-20 | A titled chapter 2 | The window is shown | The head overlay sits 4 em below the sheet's `page.pad-top` and 2 em above the first line, centred, `page.ink-muted` (5.5:1 on Paper), and the buffer text of chapter 2 does not contain the title. |  |
| FR-20 | An untitled chapter and a chapter whose title is 200 characters long | Each is shown | The untitled chapter reserves the same head space with no overlay text; the long title wraps inside the sheet width without overlapping the first paragraph. |  |
| FR-21 | A book whose chapter 2 is empty and whose last chapter is empty | The author moves the caret into each empty chapter | Each empty chapter shows head, `page.pad-top`, one empty line, `page.pad-bottom` in that order (bible §6.4 empty-chapter row as decided on 2026-12-22), the caret is on the empty line, and the sheets do not overlap. |  |
| FR-21 | The author types one character in an empty chapter and deletes it | Both edits run | The chapter returns to the empty layout without a jump of the neighbouring sheets. |  |
| FR-22 | A book with a titled first chapter | The window is shown | The head's top edge lies `page.pad-top` plus 4 em below the sheet top (bible §6.4 'Top spacing' as decided on 2026-12-22). |  |
| FR-22 | The same layout at zoom 200 % and 50 % | Each zoom is applied | The sum scales with zoom and the head never crosses the sheet top edge. |  |
| FR-23 | A chapter of 3 paragraphs | The window is shown | Paragraphs 2 and 3 have a 2 em first-line indent, paragraph 1 has none, line pitch is 1.75 times body size, and the body font is the `type.body.default` token or its serif fallback. |  |
| FR-23 | A paragraph after a scene break and a flush paragraph | Each is shown | Both start with no indent; a hyphenation or justification the toolkit cannot render is recorded as a canon gap, not silently dropped (OQ-M6-09). |  |
| FR-24 | A chapter with a scene break between two paragraphs | The window is shown | The glyph is centred, uses `page.ornament` (`#7c5d26`, 5.8:1 on Paper) and has 1.5 em spacing above and below (bible §4.3 `type.scene-break`). |  |
| FR-24 | The caret placed across the scene break with arrow keys, and Backspace on it | Each key is pressed | The caret moves past the break in one step per key, and Backspace follows the session rule for the break (removes it as one Undo step or is refused with a message), never corrupting neighbouring text. |  |
| FR-25 | The repository after the change | A contract test scans `src/` and the stylesheet for colour literals | Every literal appears only in the page stylesheet or `PageTheme` and equals a bible §4.1 value; chrome CSS contains none (bible §9). |  |
| FR-25 | A test that mutates one `PageTheme` colour | The page is drawn | The change is visible in both the sheet drawing and the CSS-styled text, showing one source of truth. |  |
| FR-26 | The system high-contrast preference set on in a test | The editor is shown | Sheet, ink and muted ink use the bible §4.5 high-contrast values, and the head is still readable (contrast at least 7:1). |  |
| FR-27 | A book open at zoom 100 % | The author presses Ctrl+plus until the limit, then Ctrl+0 | Zoom stops at 200 % (bible §4.4 range), sheet width and head spacing scale by the same factor, and Ctrl+0 returns to 100 %. |  |
| FR-27 | Zoom at 50 % then Ctrl+minus | The key is pressed again | Zoom stays at 50 %, no layout error occurs, and the zoom change creates no history entry and no flush. |  |
| FR-28 | A synthetic book whose chapter holds content outside plain prose (protected content) | The book is opened | The block uses `page.ink-muted`, a dashed 1 px edge and the label 'Kept as in the file' (bible §6.4 read-only row), is announced as read-only, and the book opens instead of refusing. |  |
| FR-28 | The caret inside the block | The author types and presses Delete | The edit is refused with the rollback notification, the file content is byte-identical after the flush, and the session history is unchanged. |  |
| FR-29 | The caret in chapter 2 | The author presses F2, types 'The Crossing' and presses Enter | The title changes through a session metadata command as one Undo step, the head overlay and the BOOK row show the new title, the buffer text is unchanged and the caret returns to its previous position (NAT-04). The popover is a `GtkPopover` anchored to the head, not a dialog, and its entry has the Libadwaita focus ring (bible §6.1, §8). |  |
| FR-29 | The rename popover open | The author presses Esc, or confirms an empty title | Esc leaves the title unchanged and returns the caret; an empty title makes the chapter untitled (head space kept) and is one Undo step. |  |
| FR-30 | A book of 3 titled chapters under the AT-SPI readback | The readback runs | Three heading nodes of level 1 appear with the chapter titles as names, in manifest order, and the text region exists beside them (bible §6.4 accessibility; reading order recorded as an owner check item). |  |
| FR-30 | An untitled chapter | The readback runs | No empty heading is exposed for it, and the chapter is still reachable from the BOOK pane with an accessible name 'Chapter N'. |  |
| FR-31 | The caret in chapter 2 of 3 | The author activates 'New chapter' | A new untitled empty chapter is chapter 3 of 4, the caret is on its empty line, its sheet appears, the BOOK pane lists it, and one Ctrl+Z removes it. The new BOOK row uses `.navigation-sidebar` row state 'selected' and the 'New chapter' row is a flat row at the bottom of the list, not in the header bar (bible §6.3). |  |
| FR-31 | A failing barrier flush during the insertion | The action runs | No chapter appears in the buffer or BOOK pane, the banner shows, and nothing is written partially. |  |
| FR-32 | Chapter 2 of 3 with the caret inside it | The author presses Shift+Ctrl+Up, then Ctrl+Z | The chapter becomes first with its text, title and sheet; the BOOK pane order follows; the caret stays in the moved chapter; Undo restores the order. The shortcut is Shift+Ctrl+Up/Down, not an Alt shortcut (bible §6.3, HIG reservation). |  |
| FR-32 | The first chapter and Shift+Ctrl+Up | The key is pressed | Nothing changes, no history entry is created, and the menu entry 'Move up' is insensitive. |  |
| FR-33 | The BOOK pane with 4 chapters | Row 4 is dragged above row 2 | The manuscript order matches the new BOOK order as one Undo step, and the dragged row shows the lifted-shadow state with a dashed origin slot (bible §6.5 dragging state vocabulary). |  |
| FR-34 | The caret in the middle of chapter 2 | The author activates 'Split chapter here', then Ctrl+Z | Chapter 2 ends before the caret and a new chapter holds the rest, the buffer text is unchanged, the caret is at the start of the new chapter, and Undo rejoins them. |  |
| FR-34 | The caret at the very start of chapter 2 | The author activates the action | The result is an empty chapter 2 followed by the text, or a refused outcome with a message, exactly as the session defines; the text is never lost. |  |
| FR-35 | Chapters 1 and 2, chapter 2 untitled | The author activates 'Merge with previous' | One chapter holds both texts in order, the caret is at the join, the BOOK pane shows one row fewer, and Ctrl+Z restores both chapters. |  |
| FR-35 | Chapter 2 with a title | The author activates the action | The merge is refused with the boundary-refusal message, no text or title changes, and the history is unchanged. |  |
| FR-36 | Chapter 2 of 3 with text | The author activates 'Delete chapter' | The chapter and its sheet disappear, an `AdwToast` with 'Undo' shows for 5 s (bible §6.8 reversible result), no `AdwAlertDialog` opens, and the Undo button or Ctrl+Z restores the chapter with its text and title. |  |
| FR-36 | The only chapter of a book | The author activates the action | The action is insensitive or leaves one empty chapter, as the session defines, and the book always keeps at least one chapter. |  |
| FR-37 | A join started by Backspace inside a `delete-range` emission | The command runs | It executes from an idle callback after the emission (or after the emission is stopped), never inside the handler, and the registry matches the projection afterwards. |  |
| FR-37 | A structural command while a flush job is in flight | The command is requested | The barrier waits for the job through the session, the command then applies once, and the history has exactly one new entry. |  |
| FR-38 | The caret at the end of a paragraph | The author presses Enter once | A paragraph break is inserted, the caret is on the new empty paragraph, and the Enter is one typing edit. |  |
| FR-38 | The caret in the middle of a paragraph and a selection | Enter is pressed in each case | Mid-paragraph Enter splits the paragraph; Enter over a selection replaces it with a break; text is never lost. |  |
| FR-39 | The state after one Enter on an empty line | The author presses Enter again with no other input between | A scene break is created (shown per bible §4.3 `type.scene-break`), the caret is on the paragraph after it, and Ctrl+Z returns to the single-Enter state. |  |
| FR-39 | Enter, then an arrow key, then Enter | The sequence runs | The arrow key resets the gesture count, so the second Enter creates only a paragraph, not a scene break. |  |
| FR-40 | The state after two Enters | The author presses Enter a third time | A new untitled chapter begins at the caret with its own sheet, the scene break is not left behind, the BOOK pane lists it, and Ctrl+Z returns to the scene-break state. The new chapter's head space follows `type.chapter-head` and the sheet geometry of bible §4.4. |  |
| FR-40 | The third Enter at the end of the last chapter, and a third Enter whose structural command fails at the flush barrier | Each case runs | A new last chapter appears in the first case; in the second no chapter appears and the banner shows, and no text is lost. |  |
| FR-41 | An IME preedit active and Enter pressed to commit it | The author commits the composition with Enter | The Enter commits the composition only and counts as no gesture step; a following Enter counts as the first. |  |
| FR-41 | Enter, paste, Enter, then Enter after a pause longer than the grouping gap | The sequence runs | Paste and other typing reset the count; the Enter after the pause starts a new count at one. |  |
| FR-42 | A selected word | The author presses Ctrl+B, then Ctrl+B again | The word is shown bold, then plain, through text tags that follow the model, and the toggle state is reflected in the action state (accessible, not by colour alone). Toggle state is shown by the action state and the text weight or decoration, never by colour alone (bible §1 rule 4, §8). |  |
| FR-42 | A selection spanning two chapters, and a selection inside a read-only block | Ctrl+I is pressed | Italic applies to each chapter's part without altering boundaries; the read-only block is not changed and the refusal message is shown. |  |
| FR-43 | A normal paragraph | The author applies 'Flush paragraph' | The first-line indent is 0 and the style is stored; applying 'Poetry' instead gives a 2.5 em inset each side with no indent. Poetry inset equals `type.poetry.inset` (bible §4.3). |  |
| FR-43 | A selection across three paragraphs | The author applies 'Poetry', then Ctrl+Z | All three paragraphs change in one step and one Undo restores all three. |  |
| FR-44 | Bold, italic and a poetry paragraph applied, then the book closed with a flush | The book is reopened | The same marks and paragraph style appear and the Markdown on disk round-trips to the same model. |  |
| FR-44 | Formatting applied, then Ctrl+Z and Shift+Ctrl+Z | Each key is pressed | The formatting disappears and returns with the buffer equal to the projection each time. |  |
| FR-45 | A book open in a 1000 px window | The window is shown | The start zone has Back to Library and the BOOK toggle as flat icon buttons with tooltips, the end zone has the MARGIN toggle and the primary menu (`open-menu-symbolic`), there is no bottom bar, and no colour literal appears in chrome CSS (bible §6.1, §9). |  |
| FR-45 | Only the Manuscript view exists in this milestone | The header centre is inspected | The `AdwViewSwitcher` is absent (no control for a view that does not exist) and the header centre shows the book title; this is a recorded CANON GAP (OQ-M6-12). |  |
| FR-46 | A book of 4 chapters and the caret in chapter 3 | The BOOK pane is opened with F9 | Chapter 3 is the selected row, each row shows the title (or 'Chapter N') and its word count, the pane heading uses `type.pane-heading` at 260 px width, and the rows are at least 34 px high. |  |
| FR-46 | A chapter is merged, split and reordered in turn | Each change is applied | The list updates from the change report without a rebuild flicker, a row activated with Enter moves the caret to that chapter's start and scrolls it into view, and Esc returns the caret to where it was. |  |
| FR-47 | The caret in chapter 2, then moved to chapter 4 | The MARGIN pane is open with Shift+F9 | It shows chapter 2, then chapter 4, with the `type.pane-heading` 'MARGIN' (bible §6.3), and no Placeholders or Darlings section (those arrive in the notes milestone; see OQ-M6-11). |  |
| FR-47 | The pane open on an untitled chapter | The pane is read | It shows 'Chapter N' with its word count and has no inert button. |  |
| FR-48 | A 1000 px window | F9 and Shift+F9 are pressed in turn | Each pane opens and closes and the caret stays in the text view; the pane width is 260 px and can be set between 200 and 360 px. |  |
| FR-48 | A window of 700 px | F9 is pressed | The pane overlays the sheet through `AdwOverlaySplitView` collapsed state (`breakpoint.narrow` 720 sp) instead of shrinking it. |  |
| FR-49 | Both panes open and focus in the text | F6 is pressed five times | Focus visits corner status, BOOK, MARGIN, header bar and then page, each showing the Libadwaita focus ring. |  |
| FR-49 | Both panes closed | F6 is pressed | Closed panes are skipped and focus never lands on a hidden widget; Shift+F6 reverses the order. |  |
| FR-50 | A selection of 12 characters in chapter 3 at a given scroll offset | The author opens BOOK with F9, activates a menu and a dialog, and returns with Esc each time | Caret, selection range and vertical scroll are identical (within 0 px) after each return. |  |
| FR-50 | The excursion changes the document (a chapter before the caret is deleted from the BOOK pane) | The author returns | The caret is restored in its chapter at the same offset, adjusted by the report, and is visible; no selection is left pointing past the end. |  |
| FR-51 | The caret in chapter 2 of 4 | The author presses Ctrl+Page Down twice, then Ctrl+Page Up | The caret is at the start of chapter 4, then chapter 3, and the BOOK and MARGIN panes follow. |  |
| FR-51 | The caret in the first chapter and Ctrl+Page Up | The key is pressed | Nothing happens and no message appears; likewise Ctrl+Page Down in the last chapter. |  |
| FR-52 | A book in a 1000 px window with both panes closed | The window is shown | The labels sit on the desk in `page.ink-muted` with `.numeric .caption`, never over the sheet; with a pane open the label moves into that pane's footer above a 1 px separator (bible §6.2). |  |
| FR-52 | A save error occurs, and the window is narrower than 600 sp | Each condition is met | The save error is announced at once through the live region while counts are announced on request only; below `breakpoint.compact` both labels move into the header subtitle. |  |
| FR-53 | A chapter with 'l'amico mio' and 'dell'anno' in Italian text (assumed counting rule of parent OQ-20) | The counter reads the text | Words follow the Unicode word-segment rule with elisions counted as two words, titles and notes excluded, and equal the GTK-free count function's result. |  |
| FR-53 | The 150,000-word fixture and 200 typed characters | Typing runs | The count never rescans the book (scan counter is 0) and the total equals a full recount at the end. |  |
| FR-54 | A book with chapters 'Arrival' and 'Aftermath' | The author presses Ctrl+L, types 'af' and presses Enter | The popover (`GtkPopover` with `GtkSearchEntry` and `GtkListView`, bible §6.1) lists the matches with the typed letters in bold, Enter jumps to the first match, and Esc instead returns the caret unchanged. |  |
| FR-55 | The author typing continuously for 2 s | The time passes | The chrome opacity reaches 0.55 (bible §5, §6.2) and the save banner stays at full opacity. |  |
| FR-55 | Dimmed chrome, with system high contrast on or animations disabled | The pointer moves, and the other conditions are tested | Opacity returns to 1 at once on pointer motion; with high contrast on, dimming does not occur; with animations disabled the change is instant. |  |
| FR-56 | A window resized to 650 sp, then 580 sp | Each width is applied | At 650 sp the panes overlay and the corner labels stay; at 580 sp the labels appear in the header subtitle (bible §5 breakpoints), and no text or control is clipped. |  |
| FR-57 | The caret in chapter 3 at offset 120 before Back to Library | The same book is opened again in the same run | The caret is at chapter 3 offset 120 (clamped if the text changed outside) and visible; the Undo history is empty because the session was discarded (D-07). |  |
| FR-58 | The keyboard smoke driving every action in the table of accelerators | The script runs with no pointer events | Each action takes effect, focus order matches bible §6.1 F6 order, and the run finishes inside the 60 s budget twice. | `tests/keyboard_smoke.py` |
| FR-58 | The shortcuts window opened with Ctrl+question mark | It is inspected | It lists exactly the delivered actions (no Notes, Outline, Darlings, Find or spell actions) with the same accelerators as the table, as an `AdwShortcutsDialog` (bible §6.1). |  |
| FR-59 | The constants list with Ctrl+Z, Shift+Ctrl+Z, Ctrl+B, Ctrl+I, Ctrl+U, F2, F6, F9, Shift+F9, Ctrl+L, Ctrl+Page Up/Down, Shift+Ctrl+Up/Down, Ctrl+plus/minus/0 | `validate(descriptors, SHELL_ACCELERATORS)` runs | No clash is reported, and the window-level Ctrl+Z reaches `win.undo` before the text view's own binding. |  |
| FR-59 | A test that adds a duplicate accelerator | The validation runs | It fails with the clash named. | `feature_actions.rs` `every_offered_action_has_a_handler` (stays valid) |
| FR-60 | A failure injected into the flush (fixture-gated, not in the Flatpak) | The flush fails after typing | An `AdwBanner` shows at the top of the content area with translated text, persists across view and pane changes, and no success toast is ever shown (bible §6.8). |  |
| FR-60 | The failure is then fixed and the author retries | The retry succeeds | The banner disappears because `FlushState` is `Clean`, not because of one call result, and the corner status shows 'Saved'. |  |
| FR-61 | 200 characters typed and a failing flush | The failure occurs and the author continues typing 50 more characters | All 250 characters are in the buffer and in `session.manuscript()`, Undo still works, and nothing is cleared or reloaded. |  |
| FR-61 | A failure classed as requiring reopen | The author keeps the window open | The text remains readable and selectable, and edits are refused with the banner explanation rather than silently dropped (as the session defines). |  |
| FR-62 | A pure decision function mapping each `FlushState` and `StorageFailure` to a banner model | Unit tests cover all variants | Failed shows, Clean clears, Dirty and Flushing keep an existing banner, and the function has no wildcard arm. |  |
| FR-62 | A flush that fails, then a second job that succeeds without a user action | The poll sees Clean | The banner clears. |  |
| FR-63 | A `NothingWritten` failure | The author activates 'Try again' on the banner | `retry_recovery` or a new flush runs, and the banner clears on success or stays with updated wording on failure; focus is not moved. The banner action is a Libadwaita banner button (bible §6.8 `AdwBanner` pattern) with the Libadwaita focus ring. |  |
| FR-63 | 'Try again' pressed twice quickly | Both activations arrive | Only one job runs and the action is insensitive while it runs. |  |
| FR-64 | An external edit of a chapter file while the editor has unflushed text | The next flush reports `ExternalChange` | The banner states that the file changed outside Stesura with the two actions; no automatic retry is made and the editor text is kept. The two actions sit in the `AdwBanner` pattern of bible §6.8, with the destructive one never the default. |  |
| FR-64 | Each action activated in turn on separate runs, one with a `ChapterConflict` | The reconcile completes | 'Keep my text' writes the editor text, 'Load and reapply' shows the merged text with the conflicting chapter named in the details; in both cases no word of either version is lost and the buffer equals the projection. |  |
| FR-65 | An `Unrecoverable` failure | The banner is shown | The wording matches the `ReopenRequired` text 'Copy your unsaved text and reopen the book', and both actions are present and keyboard reachable. Both actions use the `AdwBanner` pattern of bible §6.8 and are named by their result (bible §3 voice). |  |
| FR-65 | 'Copy all text' activated, then 'Reopen book' | Each runs | The clipboard holds the full projection text with chapter breaks as blank-line separators; Reopen closes the session through `close` and opens a new one from disk. |  |
| FR-66 | Each `StorageFailure` variant and `recovered` flag | The details are generated | Every variant has non-empty translated text, none contains '/', '\\', '.toml' or manuscript content (extends the no-developer-text test). Wording follows the bible §3 voice: sentence case, no exclamation mark, no promotional text. |  |
| FR-66 | The details shown on an `AdwAlertDialog` or popover | The author activates 'Show details' and closes it with Esc | Focus returns to the text and the banner remains. |  |
| FR-67 | A session in ExternalChange | The clock advances by 10 minutes | No flush job starts (counter 0) and the banner remains. |  |
| FR-67 | The same state after the author edits more text | An edit occurs | The text is kept and recorded in memory, no write is attempted, and the banner stays. |  |
| FR-68 | A failed flush and the author pressing Ctrl+W or the window close button | The close request arrives | The window stays open, an `AdwAlertDialog` appears with a destructive 'Close without saving' response and Cancel as the default (bible §6.8), and the banner is intact. |  |
| FR-68 | A clean state and the author closing the window | The close request arrives | The closing flush runs through `flush_and_wait`, completes within the NFR bound, and the window closes with no dialog. |  |
| FR-69 | Focus in the text view and a flush failure | The banner appears | `focus_widget` is unchanged, the accessible announcement carries the banner title, and the chrome dimming does not reduce the banner opacity. |  |
| FR-69 | A non-critical event (successful autosave) | The save completes | No dialog, banner or toast appears, and focus stays in the text. |  |
| FR-70 | The failure text module | A test enumerates every variant | Each has a distinct non-empty message in English and Italian catalogs, no message contains developer text, and adding a variant without wording fails compilation. Strings follow the bible §3 voice (sentence case, no exclamation marks, actions named by result). | `error_text.rs` tests (extended) |
| FR-70 | The Italian locale smoke | The banner strings are rendered | They appear in Italian, with the plural forms through `ngettext`. |  |
| FR-71 | The isolated library with no books | The author creates a book titled 'Prova' | A book of one empty untitled chapter opens, the caret is on its empty line, the BOOK pane shows one row, and the book is listed after Back to Library (bible §6.6 first tile). |  |
| FR-71 | A book title with Unicode (漢é🌱) and an empty title | Each is submitted | The Unicode title is stored and listed intact; the empty title is refused with a translated message. |  |
| FR-72 | The release-profile build run with a synthetic home | The author creates, edits and closes a book | Every file written lies under the development library directory (checked by filesystem trace), and the real user library path is never opened. |  |
| FR-72 | An override path pointing outside the allowed rules (relative path, symlink, existing non-empty directory) | The override is given | It is rejected before any write, with an exit message, leaving the filesystem unchanged. |  |
| FR-73 | `--library-dir` with a new empty directory | The smoke is started | The smoke uses only that directory and writes its books there (create-only, EC-33). |  |
| FR-73 | The option with an existing directory holding foreign files | The smoke is started | The run refuses to start and reports why; nothing is written. |  |
| FR-74 | The generator run twice with the same seed | Both outputs are compared | The libraries are byte-identical and have 100 chapters, about 150,000 words, an empty middle chapter and an empty last chapter. |  |
| FR-74 | The Flatpak build contract test | It scans the build | The generator and the `fixture` feature are absent from the shipped manifest and binary features. |  |
| FR-75 | The repository after the change | The golden smoke and catalog gate run | `tests/golden/smoke-en.txt` has no `refuses_two_chapters` line, the msgid 'The current editor only supports one chapter…' is absent from every `po/` file, and the smoke passes. | `smoke/failure.rs`, `tests/golden/smoke-en.txt`, `po/*` |
| FR-75 | A book of 3 chapters | It is opened | It opens with all chapters and no `MultiChapterUnsupported` path is reachable from the interface. |  |
| FR-76 | `Cargo.toml` and the Flatpak manifest after the change | `python3 tests/test_flatpak.py` and `tests/test_packaging.py` run | They pass with the updated pinned commands (`--release`, install from `target/release`) and still reject the mutation tests for a debug build, a `--features` flag and a changed path. | `tests/test_flatpak.py` `test_offline_locked_build`, `test_build_commands_are_pinned` |
| FR-76 | The draft pull request is opened | The Flatpak workflow runs on the exact SHA | A bundle built with the release profile exists as the run's artifact; a cancelled or skipped run is not counted, and no local Flatpak build is claimed. |  |
| FR-77 | README and the DEVELOPMENT.md checkpoint | A reviewer follows the steps in a clean container-or-user session using the CI artifact | Each step names a command that exists, the library path matches the isolation rule, and the text says 'development, not release'. |  |
| FR-77 | A documentation check | The documents are searched for claims | No sentence claims owner check, Orca, IME or Wayland results that were not performed. |  |
| FR-78 | The smoke run under Xvfb | `cargo run -p stesura -- --smoke` runs | The golden output matches `tests/golden/smoke-en.txt` with the new scenario lines, and a scenario that fails an assertion aborts the run. | `tests/golden/smoke-en.txt`, `smoke-en-fixture.txt`, `smoke/*.rs` |
| FR-78 | The Italian smoke and the keyboard smoke | Both run | The Italian locale check passes with the new msgids translated, and the keyboard smoke with the new accelerators finishes under 60 s. |  |
| FR-79 | The workflow and `tests/test_packaging.py` | The contract test runs | It requires the root-crate floor, the keyboard-script unit test step and the existing core floor (873), and rejects a mutation lowering any of them. | `tests/test_packaging.py` `CORE_TEST_FLOOR` |
| FR-80 | The release build on the fixture | The measurement harness types 500 characters at book start, middle and end | p50, p95 and maximum of input-to-render and handler time are written to `DEVELOPMENT.md` with the hardware and build flags. |  |
| FR-80 | A harness that cannot render (no display) | The measurement is requested | It reports 'not measured' with the limitation and does not substitute a made-up figure. |  |
| FR-81 | The checklist document | A reviewer reads it | Every MC-03 item (writing, cross-chapter selection, scroll and resize, IME, Orca, keyboard only) has steps, an expected result and a result field, plus fields for GNOME, Wayland, IBus, Orca, GTK and libadwaita versions. |  |
| FR-81 | The milestone close | STATUS and `DEVELOPMENT.md` are read | MC-03 is shown as open (not performed) and no document claims Orca or IME acceptance of the production editor. |  |
| FR-82 | The bible and `DEVELOPMENT.md` after the change | They are reviewed | Each gap carries a `CANON GAP` marker and a recorded owner decision or an open item, and the drop cap remains deferred to the paginated widget. |  |
| FR-12 | A debug build open on a three-chapter book | A divergence is injected and the next structural event runs the full comparison | The buffer is refilled from the session, the caret is restored by position, an `AdwToast` (bible §6.8 short feedback, no Undo, announced politely) says the page was refreshed, the refill counter is 1, and the smoke fails on any refill in a clean run (EC-21). |  |
| FR-15 | A book with unflushed typing and the injected clock | The state goes Dirty, Flushing, Clean | The corner status label follows the state in `CornerStatus/desk` (bible §6.2): "Saving" for Dirty and Flushing, "Saved" for Clean, "Not saved" for Failed, in `.numeric .caption` `page.ink-muted`, and typing while a job is in flight keeps the state Dirty with one further flush (EC-30). |  |
| FR-16 | A pane is open and unflushed typing exists | The window loses focus and then the author presses Back to Library | `CornerStatus/pane-footer` shows "Saving" then "Saved" without a modal dialog, the library appears after one `flush_and_wait`, and the caret and scroll are held for FR-57. |  |
| FR-26 | System high contrast on, then switched off while the book is open | The style manager reports the change in each direction | The Paper values return exactly (sheet, ink, muted ink, edge from bible §4.1, edge shadow restored), the buffer and history are unchanged, and the dimming rule of bible §6.2 is active again (EC-46). |  |
| FR-33 | The BOOK pane with 4 chapters | Row 2 is dragged onto its own position, a drag is cancelled with Esc, and the pane has a single chapter | No history entry is created, the lifted-shadow state ends without a change of order (bible §6.5 dragging vocabulary), and Shift+Ctrl+Up/Down gives the same result as a completed drag. |  |
| FR-34 | The caret in a chapter in the Manuscript page | The author opens the primary menu "Chapter" and activates "Split chapter here" | The new `.navigation-sidebar` row (bible §6.3) appears below the current one in state "selected", the new head space is reserved per `type.chapter-head`, and one Ctrl+Z removes both the row and the sheet. |  |
| FR-34 | The caret inside an unknown inline, and at offset 0 and at the end of a chapter | The action is activated in each case | Inside the inline: `Rejected(ProtectedContent)`, a toast without Undo (CANON GAP, OQ-M6-14), nothing changes; at offset 0 the whole text moves to the new chapter and the original becomes `ManuscriptPage/empty-chapter`; at the end the result equals "New chapter" (EC-24). |  |
| FR-35 | Chapter 2 is titled | The author activates "Merge with previous" | A short `AdwToast` without Undo names the titled reason, announced politely, and both chapters, titles and history stay unchanged (bible §6.8; CANON GAP, OQ-M6-14); the action is insensitive on the first chapter. |  |
| FR-37 | A structural command is requested inside a `delete-range` emission | The emission ends | The idle callback runs the command once at HIGH priority before the next input event, the registry and BOOK pane equal the projection, and a stale idle after close does nothing (EC-33, EC-34). |  |
| FR-44 | Bold, italic, underline and strike on four words | The page is shown | Each mark renders per bible §4.2 (marks on the page), the toggle state is also shown by action state, never by colour alone (bible §1 rule 4, §8), and the file reopened shows the same marks. |  |
| FR-51 | The caret moves by Ctrl+Page Down | The caret enters chapter 4 | The BOOK row for chapter 4 is "selected" and the MARGIN pane heading shows chapter 4 (`SidePanes/current-chapter`, bible §6.3), and the chapter start is scrolled into view. |  |
| FR-53 | Two chapters of different length and 200 typed characters in one | The corner status is read | Chapter and total words follow `count_words` in `CornerStatus/desk` (bible §6.2, `.numeric .caption`), plural forms through `ngettext` in English and Italian, and only the touched chapter was recounted. |  |
| FR-54 | The popover open with no matching title | The author types "zz" and presses Enter, then Esc | `GoTo/no-match` shows "No chapter matches" (bible §6.1 Go to popover), Enter does nothing, Esc closes the popover and returns caret, selection and scroll (EC-06, FR-50); an untitled chapter is listed as "Untitled chapter". |  |
| FR-56 | A window of exactly 720 sp, 719 sp, 600 sp and 599 sp, then widened again | Each width is applied | Panes overlay below 720 and not at 720, corner status moves to the header subtitle below 600 and not at 600 (`CornerStatus/subtitle`, bible §5), and widening restores the desk layout with no loss of caret or scroll. |  |
| FR-57 | A book left at chapter 3, then chapter 3 is deleted, and a different book is opened | The first book is opened again, and the second book is opened for the first time in the run | The first opens with the caret at the start of the nearest following chapter; the second opens at the start of the book; positions of one book never apply to another (OQ-M6-16). |  |
| FR-61 | A retryable failure and the author typing on | The banner is up for 60 s of injected time | `Feedback/save-error` (`AdwBanner`, bible §6.8) stays with unchanged text, the announcement count is 1 for the state change (not one per 800 ms retry), the corner status reads "Not saved", and no success toast ever appears (EC-19). |  |
| FR-62 | A `Failed` state followed by a `Flushing` poll and a `Dirty` poll with the failure unresolved | Each poll is mapped | The banner stays visible with unchanged text through both; only `Clean` hides it (see OQ-M6-QA-01 for how the previous state reaches the model). |  |
| FR-67 | `Failed(ExternalChange)` with the banner shown | 10 minutes of injected time pass and the author keeps typing | The started-job counter stays 0, the text is recorded in memory, the banner `Feedback/save-error` stays with the two choice buttons, and the destructive choice is never the default (bible §6.8). |  |
| FR-79 | The root-crate step and the contract test | The counted tests run | The counted value equals the floor in the workflow, `ignored == 0` for both crates, the core floor is still at least 873, and a mutation that lowers any value, removes the keyboard-script unit-test step or makes a step tolerate failure is rejected. |  |
| FR-82 | The bible after the change | Each of the four gaps (hyphenation and justification, refused-merge notice, single-view switcher, drop cap) is looked up | Each has a `CANON GAP` marker and a dated owner decision or an open item in `DEVELOPMENT.md`, and the extra architect gaps (Shift+Ctrl+N, banner multi-action layout, Shift+Ctrl+Up/Down scope, placeholder chips) are listed with the same treatment. |  |

The 20 rows that follow the PM row for FR-82 were added by sp-qa: negative and edge-case rows for the Should FRs that had one row, and canon-compliance rows for UI-visible FRs that had none. No row written by sp-pm was changed or removed. Rows that depend on a hook or counter use the list in OQ-M6-QA-17.

#### 7.3.1 Owner check 1 (MC-03): manual checklist, not an automated test

This is a checklist for the owner to run on real GNOME Wayland with the release-profile test bundle and the synthetic 150,000-word fixture copied into the development library (FR-77, FR-81). It is delivered as `docs/testing/owner-check-1.md`. Nothing in this specification, in the checkpoint or in the CI output claims that any item passes: every result field below starts as "open", and MC-03 stays open when the build ends. Spike Orca statements are not acceptance of this editor (OQ-M6-35). Xvfb, the smoke and the Flatpak sandbox smoke do not substitute for any row.

| Item | Area | Steps (summary) | Expected | Result |
|------|------|-----------------|----------|--------|
| OC-00 | Session record | Record GNOME Shell, Wayland session, GTK, libadwaita, IBus (and engine), Orca, the Flatpak run URL and SHA, hardware | Every version field filled before the other rows | open |
| OC-01 | Writing | Write for 30 minutes across several chapters of the fixture, including at the start, middle and end of the book | No lost word, no stutter the owner judges unacceptable, caret never loses its place, saved state follows | open |
| OC-02 | Cross-chapter selection | Select from chapter 1 to chapter 3 with mouse and keyboard; delete, cut, type over, paste, drag and drop; Undo and Redo each | Only the selection changes, titles and chapters stay, Undo restores | open |
| OC-03 | Chapter boundary | Backspace at the start of an untitled chapter, Delete at the end of the previous one, and the same at a titled chapter | Merge as one Undo step, or the refusal message; nothing deleted silently | open |
| OC-04 | Scroll and resize | Scroll the whole book, resize the window from narrow to wide, zoom 50 % to 200 % | Sheets stay aligned with text, no jump, no overlap, empty and last chapters look right | open |
| OC-05 | IME | With IBus type a composed text (for example Japanese) inside a chapter and over a cross-chapter selection, and dead keys in Italian | Composition stays in the preedit until commit; one Undo step per commit | open |
| OC-06 | Orca | Heading navigation through chapter heads, the BOOK pane, the corner status, the save-error banner announcement, caret reading while typing | Chapter titles read as headings, banner announced once, no reading of the dimmed chrome as an error | open |
| OC-07 | Keyboard only | Run the whole structure workflow (new, rename, move, split, merge, delete, Go to, panes, shortcuts window) with no pointer | Every action reachable, focus ring visible, F6 order as the bible states | open |
| OC-08 | Save failure | Make the library directory read-only, type, then restore it; then change a chapter file with another program and type | Banner appears with no focus change, text stays, the offered actions work, no automatic retry after the external change | open |
| OC-09 | Display settings | 200 % text scale, system high contrast, dark style, animations off | Layout holds, contrast variants apply, dimming and reveals are instant when animations are off | open |
| OC-10 | Install and isolation | Follow the README install steps on a clean user; check the real library is untouched | Steps work as written, only the development library changes | open |
| OC-11 | Feel | Owner's judgement of typing latency and scroll smoothness on the owner's hardware, next to the recorded figures | Recorded as feel, not as a measurement | open |

Sign-off line (left empty): owner, date, outcome (pass, pass with notes, fail), follow-up items.


---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

- [ ] **OQ-M6-01** — [ASSUMED] The M5 `EditingSession` API as it stands is the contract; M6 changes the core only where the architect finds a needed addition. The coordinate arithmetic that applies a `ChangeReport` to chapter spans (`apply_report`) must be testable without GTK; whether it lives in the core or in the application crate is for sp-architect.
- [ ] **OQ-M6-02** — [ASSUMED] [BLOCKING FOR sp-architect] Formatting (FR-42 to FR-44) needs the session to express inline marks and paragraph styles in the projection. The assessment found no formatting edit command in the M5 session, and the editor reads a plain-text projection. Assumed: the M4 model already stores the marks and a minimal core addition is in scope if the session lacks the commands. If that is wrong, the formatting FRs need an owner decision on scope.
- [ ] **OQ-M6-03** — [ASSUMED] Chapter titles are overlay headings drawn in the head space, outside the buffer, and edited through the Rename action (F2) with an inline popover entry, not as editable text in the buffer.
- [ ] **OQ-M6-04** — [ASSUMED] A book whose chapters hold content outside plain prose opens, and that content is shown as a read-only block 'Kept as in the file' (bible §6.4) that edits cannot alter. The alternative of refusing to open the book is rejected because M4 round-trips such content.
- [ ] **OQ-M6-05** — [ASSUMED] Ctrl+Y is not added for Redo; Shift+Ctrl+Z is the only Redo accelerator. The existing `<Alt>Left` entry of `SHELL_ACCELERATORS` is left as is, although the bible reserves Alt shortcuts for the HIG; the owner should decide whether to move it.
- [ ] **OQ-M6-06** — [ASSUMED] The blocking `flush_and_wait` bound is 2 s at p95 for close and library return; if it is exceeded the window stays open with the banner. The value is refined after the first measurement.
- [ ] **OQ-M6-07** — [ASSUMED] Each Enter press of the three-press gesture is its own Undo step, so Undo after the third press returns to the scene-break state and after the second to the single-paragraph state.
- [ ] **OQ-M6-08** — [ASSUMED] The second Enter acts only on the empty paragraph created by the first Enter with no other input between (any key, caret move, paste or pause beyond the grouping gap resets the count). **Revised 2026-12-25:** a pause no longer resets the count, because the third Enter then made no chapter for a writer who looked at the scene break first (DOC-02).
- [ ] **OQ-M6-09** — [ASSUMED] Gelasio is not bundled in this milestone (SEC-02 licence check open, bible §10.1): `type.body.default` is declared with the serif fallback. Justification is on and hyphenation is not rendered; both shortfalls are recorded as CANON GAP items in FR-82 if `GtkTextView` cannot meet them.
- [ ] **OQ-M6-10** — [ASSUMED] Only the Paper profile is selectable. Night, Light and Brighter values are declared in the one stylesheet and `PageTheme`, but the profile switch and preferences arrive in M13 (OPT-04); system high contrast is honoured.
- [ ] **OQ-M6-11** — [ASSUMED] [OUT-OF-SCOPE-FOR-THIS-MILESTONE] The MARGIN pane shows only the caret's chapter title and word count; the Placeholders and Darlings sections and the Notes, Outline and Darlings views belong to M7 and M8. No control is shown for a feature that does not exist (parent hard constraint: no fake controls).
- [ ] **OQ-M6-12** — [ASSUMED] CANON GAP: bible §6.1 specifies an `AdwViewSwitcher` with four views. With only the Manuscript view built, the header centre shows the book title and the switcher appears when a second view exists. The decision needs recording in `DEVELOPMENT.md` or `docs/decisions/` (parent OQ-18).
- [ ] **OQ-M6-13** — [ASSUMED] Zoom is 50 % to 200 % by Ctrl+plus, Ctrl+minus and Ctrl+0, per window and not persisted; the zoom entry and persistence (EDT-06) come in M13. Zoom is a layout scale on top of the system text scale.
- [ ] **OQ-M6-14** — [ASSUMED] CANON GAP: bible §6.8 has no pattern for a refused action such as a refused chapter merge. Assumed pattern: a short non-modal `AdwToast` without Undo, announced through a live region, with variant wording per refusal.
- [ ] **OQ-M6-15** — [ASSUMED] Pane width (260 px default, 200 to 360 px) is remembered for the application run only; persistence belongs to preferences in M13.
- [ ] **OQ-M6-16** — [ASSUMED] Caret and scroll are restored on return from the library within one application run only (FR-57, Should); reopening after a restart places the caret at the start of the book.
- [ ] **OQ-M6-17** — [ASSUMED] Test isolation uses two routes: the installed development build keeps its library at `<XDG data dir>/stesura-development/library`, and automated runs use a validated, create-only `--library-dir` option. The fixture generator is a script outside the shipped build; the install steps tell the owner to copy its output into the development library.
- [ ] **OQ-M6-18** — [ASSUMED] The release-profile bundle is the artifact of the Flatpak workflow that starts automatically on the draft pull request. Dispatching the workflow, merging and publishing are not authorized, so the bundle is evidenced by that run on the exact SHA and nothing is built locally.
- [ ] **OQ-M6-19** — [ASSUMED] Corner status shows chapter, position, total words and save state. 'Words today' needs goals tracking (GOA, M13) and is omitted. Word counting follows parent OQ-20 (Unicode word segments of body text, elisions counted as two words) until specification Q-01 is decided.
- [ ] **OQ-M6-20** — [ASSUMED] The pending M5 assumptions OQ-M5-24, OQ-M5-26, OQ-M5-27 and OQ-M5-29 are used at their current values (reload behaviour after 'Keep my text', external chapter add while dirty). If the owner changes them, FR-64 and FR-65 follow.
- [ ] **OQ-M6-21** — [ASSUMED] The NFR-01 thresholds (50 ms input-to-render, 10 ms handler) apply to the whole 150,000-word book and are measured under Xvfb on the development host with the release profile; they are not claims about real Wayland. The owner repeats the feel check in owner check 1 and the hardware is recorded.
- [ ] **OQ-M6-22** — [ASSUMED] Initial budgets for sheet drawing (8 ms), open time (5 s), closing flush (2 s) and memory (500 MB) are first guesses to be fixed from the first measurements, as the parent permits for NFR-02.
- [ ] **OQ-M6-23** — [ASSUMED] The root-crate test floor (FR-79, Should) takes the value counted when the new tests exist; the keyboard-script unit tests join the application workflow in the same change.
- [ ] **OQ-M6-24** — [ASSUMED] Cross-chapter selection edits follow the session's current rule (parent OQ-02: selected text removed, boundaries and titles kept, emptied chapters remain) and Backspace or Delete at a chapter boundary follow parent OQ-01 (untitled chapter merges as one Undo step; a titled chapter refuses).
- [ ] **OQ-M6-25** — [ASSUMED] Paste sanitising removes NUL and U+FFFC and turns CRLF and lone CR into LF; every other character is passed to the session, which may refuse it with a notification. Rich clipboard content is flattened to text (vision NG4).
- [ ] **OQ-M6-26** — [ASSUMED] [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Deleting a chapter is recoverable only through Undo and the toast in this milestone; keeping deleted text in Darlings is M7 (parent FR-23).
- [ ] **OQ-M6-27** — [ASSUMED] The banner offers 'Copy all text' to the clipboard but no 'Save a copy' to a file, because a file chooser portal needs a permission decision (parent hard constraint on new filesystem access). The owner may add it later.
- [ ] **OQ-M6-28** — [ASSUMED] Backspace on a scene break follows the session's rule for the break (removed as one Undo step or refused with a message); the interface adds no rule of its own.
- [ ] **OQ-M6-29** — [ASSUMED] The edit bridge prevents a refused edit before GTK applies it where possible (stopping the signal, then routing to the session) and otherwise rebuilds the buffer from the session projection and restores the selection snapshot (assessment C1). Which paths use which technique is left to sp-architect; FR-09 fixes only the outcome.
- [ ] **OQ-M6-30** — [ASSUMED] Single-replacement actions go through `replace_projected` and `ProjectedGroup` is used only for multi-replacement actions, because committing one group per keystroke defeats typing coalescing (assessment C2). The line between them is sp-architect's to draw.
- [ ] **OQ-M6-31** — [ASSUMED] A production GTK test harness (not the spike's copy) is created for FR-17 to FR-22 and the input-path smokes; spike code is lifted into `src/ui/` (geometry module with its tests, below-text snapshot layer, paste override) and not path-depended on.
- [ ] **OQ-M6-32** — [ASSUMED] The libadwaita of the GNOME 50 runtime is at least the version that ships `AdwShortcutsDialog`; this is verified at the start of the build (NFR-14). If it is older, the shortcuts window falls back to `GtkShortcutsWindow` and the difference is recorded.
- [ ] **OQ-M6-33** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Spellcheck (M9), Page views, paginated widget, drop cap, typewriter scrolling and focus mode (M10 and later), PDF (M11), placeholders and Ctrl+J (M7), Outline and Cards (M8), Find, goals, snapshots, backups, onboarding and preferences (M13).
- [ ] **OQ-M6-34** — Vision alignment (vision-canon): no conflict. The milestone serves NS and P1 (caret and scroll restored after excursions), P2 and D1 (text kept after save failure, boundary and paste rules), P4 and D2 (keyboard-only use, accessible headings, banner announcement), P5 and D3 (no modal interruption, no focus theft), B1 (GTK-free core kept) and D4 (HIG patterns). No non-goal is violated: NG4 is respected by flattening pasted content and preserving unsupported content read-only.
- [ ] **OQ-M6-35** — MC-03 (owner check 1 on real GNOME Wayland) is performed by the owner after the build from the checklist of FR-81; it stays open when the build ends, and the session versions (GNOME, Wayland, IBus, Orca, GTK, libadwaita) must be recorded then. Spike Orca results are not acceptance of this editor.
- [ ] **OQ-M6-36** — Assessment inputs: `docs/specs/sp-20261223-m6-continuous-editor-assessment/consolidated-inputs.md` with `editor-view-review.md`, `shell-window-review.md`, `spikes-canon-review.md`, `smokes-tests-review.md` and `packaging-ci-review.md`. Its critical findings C1 to C4 of the editor view (no veto or rollback, grouping, O(book) per keystroke, no incremental span model) and the spike findings (permanent tick callbacks, index-keyed registries, no replay path) are carried by FR-09, FR-03, FR-11, FR-12, FR-13 and FR-19.

- [ ] **OQ-M6-QA-01** — [TESTABILITY-BLOCKING for sp-architect] 5.1.9 defines `BannerModel::from_state(state: &FlushState)` as a function of the state alone, but FR-62 and EC-19 need the banner to stay visible, with unchanged text and one announcement, while the session is `Flushing` or `Dirty` after a failure, and to hide only on `Clean`. A pure function of the current state cannot know that the previous state was a failure. Either the model takes the previous model (or the last failure) as input, or `FlushState` is shown to carry the unresolved failure through `Flushing` and `Dirty`. The tests (U-46, FR-62, FR-61 rows) assert the stated outcome and are written against whichever signature the architect fixes.
- [ ] **OQ-M6-QA-02** — [ASSUMED] The six golden lines of 5.1.12 do not include scenarios for the sheet pixel oracle (FR-17 to FR-22), the window chrome (FR-45 to FR-57) and the accessibility readback (FR-19, FR-30). The tests S8, S9 and S10 assert them and need either three extra golden lines, for example "Continuous editor: sheets align with text", "Continuous editor: panes, status and caret return" and "Continuous editor: chapter headings in the accessibility tree", or assertions folded into existing lines. Proposal: three extra lines; `tests/golden/smoke-en.txt` and the table test of `Line` follow.
- [ ] **OQ-M6-QA-03** — [ASSUMED] Root-crate coverage (FR-79) is by pure-function unit tests only (layer L2), run by a new counted `cargo test --locked -p stesura` step, with the floor set to the counted value once the tests exist and pinned in `tests/test_packaging.py` with a mutation test. A test that needs a widget cannot run on the Rust test harness threads and is a smoke scenario instead. The `ignored == 0` rule applies to both crates.
- [ ] **OQ-M6-QA-04** — [ASSUMED] Timing tests are ordinary tests or CI commands with thresholds enforced only when `STESURA_ENFORCE_TIMING=1` is set (the name is mine; align with the M5 switch if one exists). CI on shared runners records figures and does not enforce them; the owner hardware figures come from owner check 1. NFR-01 to NFR-04 thresholds stay [ASSUMED] until the first measurement (OQ-M6-21, OQ-M6-22).
- [ ] **OQ-M6-QA-05** — [ASSUMED] FR-03 names `replace_projected` while decision M6D-04 routes single edits through `replace` because `replace_projected` costs O(book) per call. The tests assert the outcome both texts share (one typing edit per key, core coalescing) and the structural property of NFR-01 (whole-book projection counter 0 while typing); they would fail if the build used `replace_projected` per keystroke. Section 2 is not changed by me; the PM should align FR-03 with M6D-04.
- [ ] **OQ-M6-QA-06** — [ASSUMED] The input-path smoke (S2, S3) must not stand in `begin_user_action` and `end_user_action` for typing. Assumed real-input route: IM context `commit` for text, the view's own `cut-clipboard`, `paste-clipboard` and key-binding signals for edits, the real keyboard in `tests/keyboard_smoke.py`; drag and drop is replayed as the `insert-text` and `delete-range` pair GTK emits inside one user action because a real pointer drag is not reliable under Xvfb, and the scenario names that limit.
- [ ] **OQ-M6-QA-07** — Inconsistencies noticed in sections 1 to 6 (not edited by sp-qa): OQ-M6-32 cites "NFR-14", the NFR table ends at NFR-13; M6D-03 cites "EC-22" for `BorrowMutError`, the re-entrancy case is EC-32 (EC-22 is poetry on an empty paragraph); the FR-73 acceptance row cites "EC-33 create-only", which is the M5 edge-case id (EC-33 of this spec is the stale idle callback). Tests use the ids of this spec.
- [ ] **OQ-M6-QA-08** — [ASSUMED] EC-05 records that typing after a mark toggle with no selection is not marked (pending marks need a core addition). A unit test pins the current behaviour (`Unchanged`, nothing recorded) and the limitation sits in the M6 checkpoint. If the owner wants pending marks, FR-42 and its tests change.
- [ ] **OQ-M6-QA-09** — [TESTABILITY] FR-24 second row and OQ-M6-28 allow either "the break is removed as one Undo step" or "the key is refused with a message". The core's actual outcome for Backspace and Delete on a scene break must be fixed before the test can name one result. The test asserts the invariants common to both (no neighbouring text corrupted, buffer equals projection, at most one history entry, a message exactly when refused) and is tightened when the outcome is known.
- [ ] **OQ-M6-QA-10** — [ASSUMED] Where acceptance rows by the PM say "or leaves one empty chapter, as the session defines" (FR-36) or "or a refused outcome" (FR-34 at offset 0), the architect's edge cases decide: EC-07 (delete insensitive on the only chapter, `Rejected` through a test hook) and EC-24 (the whole text moves to the new chapter). The integration tests use those.
- [ ] **OQ-M6-QA-11** — [ASSUMED] Live-region and announcement behaviour is asserted through the accessible properties the toolkit sets and the AT-SPI tree (role, level, name, live-region setting), not through speech. Audible and reading-order results are items OC-06 of owner check 1.
- [ ] **OQ-M6-QA-12** — [ASSUMED] Word counting treats the typographic apostrophe (U+2019) like the ASCII apostrophe and a hyphen as a word break, as parent OQ-20 implies; the unit test records both. Specification Q-01 may change them.
- [ ] **OQ-M6-QA-13** — [ASSUMED] The pixel oracle of S8 needs the software renderer (`GSK_RENDERER=cairo`) so that snapshots are reproducible under Xvfb; a different renderer on the CI image would change pixels and the oracle compares rectangles of sheets and text lines within a fixed tolerance, not whole-image hashes.
- [ ] **OQ-M6-QA-14** — [OQ-CANON-GAP] Canon gaps this QA pass depends on, beyond the architect's list: (1) the bible has no pattern for several simultaneous banner actions; (2) there is no named accelerator for "New chapter" (Shift+Ctrl+N assumed); (3) the "Saving" and "Not saved" wording of the corner status and its live-region politeness are not stated in bible §6.2; (4) a toast announcement rule for refused actions (see OQ-M6-14). Rows that assert them carry a `CANON GAP` note or use feature-intrinsic assertions.
- [ ] **OQ-M6-QA-15** — [ASSUMED] The caret-return rule after excursions (FR-50) asserts caret, selection range and vertical scroll equal within 0 px under Xvfb with the same window size; scroll animation, if any, is disabled by the test setting.
- [ ] **OQ-M6-QA-16** — [ASSUMED] The five-minute typing run of S13 uses the injected clock, not wall time; wall-clock soak testing is part of owner check 1 item OC-01.
- [ ] **OQ-M6-QA-17** — [ASSUMED] Test hooks needed by the tests, behind `cfg(test)` or the `fixture` feature and absent from the shipped build: injected clock for the pump, chrome dimming and Enter gesture; fault injection for retryable, `ExternalChange`, `Unrecoverable`, partial publish and barrier failures; IM-context driver; counters for whole-book projection, full compare, refill, recount scan, idle redraw, `flush_and_wait`, disk operations on the main thread, session calls during an apply, started flush jobs, dialogs, toasts and focus changes. Release builds keep only the `ConsistencyStats` counters M6D-10 names.
- [ ] **OQ-M6-QA-18** — Consistency audit result: 82 of 82 FRs have at least one acceptance test (7.3); every Must FR has at least two; the Should FRs FR-26, FR-33, FR-54, FR-56, FR-57, FR-79 and FR-82 had one and now have two or more; 52 of 52 edge cases and 13 of 13 NFRs map to at least one test in 7.1 or 7.2; no test names a component or action outside sections 4 and 5. The only testability blocker is OQ-M6-QA-01.

---

## 9. Glossary

**Conditional** — omit this section if `parent_spec` is set and its §9 covers every domain term used in this spec.

<!-- If a parent_spec exists, inherit its glossary (spec §9).
     Only add terms here that are new to THIS spec or that refine
     a parent definition for this specific context.
     Do not redefine terms from the parent — reference them. -->


| Term | Definition |
|------|------------|
| | |
