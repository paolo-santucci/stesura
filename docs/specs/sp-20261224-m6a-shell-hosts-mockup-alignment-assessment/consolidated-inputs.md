# Consolidated assessment inputs: Milestone 6A (shell hosts and mockup alignment)

Static review by three code-reviewer agents (no gates were run). Per-module reports: `shell-panes-review.md`, `menus-shortcuts-review.md`, `features-registry-review.md` in this directory. The reviewers could not write files; their reports were extracted from their output and saved here by the orchestrator.

## Spec Inputs (merged)

### Cross-module findings
- **One bottleneck:** `ProjectPage::new` in `src/ui/project_window.rs` (515 lines, a roughly 130-line constructor with one field and one getter per menu section) owns every slot. Lanes 6A-A and 6A-C would collide on it, and on `src/ui/book_pane.rs` (707 lines). Split it into main-menu, corner/status and host modules BEFORE adding hosts (first task of lane A).
- **Lane file ownership and overlap:** A owns the view-stack host, MARGIN host (`margin_pane.rs`), menu host, `book_pane.rs` row-menu groups, `book_shell.rs`. B owns the new Preferences module and `feature_actions.rs` (`unregister`). C owns labels (`accelerators.rs`, `book_pane.rs`, `po/`), Rename entry, `corner_status.rs` short form. Overlaps: `project_window.rs` and `book_pane.rs` (A then C), `window.rs` (A and B), `accelerators.rs` and `po/` (B and C). B's Preferences menu item must go through the menu host: land the host skeleton first, or add the entry in a later commit.
- **Smoke traps:** `find_stack` in `src/ui/smoke/launch.rs` takes the first stack; a second stack (the view host) turns it into a silent false pass. A switcher in the header centre displaces the subtitle used by the compact corner status (the centre is a `WindowTitle`). The compact breakpoint repeats pane setters because only the last matching breakpoint applies, so a new breakpoint setter for the status form must repeat them.
- **Registry:** the core stays GTK-free, so it can name a host slot only by string id. No `unregister`, no reactive state and no accessor for registry/state outside `window.rs`. Hosts are per book (`ProjectPage` is built per `BookEditor`): state this lifetime in the host docs. The F6 region cycle must still reach MARGIN when it holds sections. Mockup 21 decides the Features page.
- **Labels:** divergent and inconsistently capitalised between `book_pane.rs`, `accelerators.rs` and `po/it.po` ("Move up" vs "Move chapter up"); the shortcut table should be the single source.

### Patterns to follow
Pure decision functions with GTK-free tests and a thin widget applier (`layout`, `corner_status`, `margin_pane::MarginText`); cloned widget handles and a Cell, no RefCell in the page; the shortcut table as the single source of labels; one module per host with a narrow API (`add_*`, `uninstall`) and registration by id and order; absence, not disabled, for what does not exist; gettext literals inside closures so catalog tools see each msgid; explicit control flow (AGENTS 2.1, 2.3).

### Anti-patterns to avoid
Adding hosts as more fields and accessors on `ProjectPage`; a closed list of menu sections; duplicated labels or width constants; a switch on feature names in a central file; a hidden global registry; a Features entry while no module exists; disabled or faked controls; single-use forwarding wrappers; untranslated fixture msgids in a shipped path.

### Tech debt that blocks or complicates
I-1 monolithic constructor; I-2 fixed menu sections; I-5 header centre is a WindowTitle; I-6 inline row menu; I-7 duplicated constant; I-8 stale comment in `corner_status.rs`; large action files (`chapter_actions.rs` 875, `navigation_actions.rs` 1106 lines) with unmeasured complexity; bible CANON GAPs already noted in `project_window.rs` (switcher in the header centre, remembered 260 px pane width: the first closes here).

### Test coverage baseline
Unit: project_window 5 (pure layout), corner_status 11, book_pane 9, margin_pane 2, core features about 12 plus library_state round trips; feature_actions 3 (vacuous without `fixture`). No unit test covers menu section building, row-menu contents, pane section order, empty hosts, switcher visibility with one vs two views, Features page absence/presence, toggling and persistence, short corner status at a narrow margin, or a test-only view/section/entry/module (MC-01). No row-menu or Preferences step in the keyboard smoke (check Shift+F10 on the row menu before relying on it for Rename). Goldens `tests/golden/smoke-en.txt` and `smoke-en-fixture.txt` change; the Italian smoke too. No recorded mockup comparison (G-08).

### Verdict
APPROVE WITH NOTES, on the condition that lane A lands the host seams and the `ProjectPage::new` split before lane C edits any shared file.
