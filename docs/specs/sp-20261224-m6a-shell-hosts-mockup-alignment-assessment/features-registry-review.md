I did not write the report to the requested path. This role is read-only and edit-denied, so the full report is inline below. The caller needs to save it as `/home/stesura-dev/stesura/docs/specs/sp-20261224-m6a-shell-hosts-mockup-alignment-assessment/features-registry-review.md`.

I read the code statically. I ran no tests, the app or any capture.

# Review: feature registry and optional modules, for M6A

**Summary.** The registry is small, well documented and well tested in core: static `COMPILED` descriptors, `validate`, `FeatureStates` with write-back of unknown IDs, and `library.toml` persistence. It is only half-wired into the GTK shell. Only actions are consumed, and `feature_actions::register` is a one-shot call. Descriptors have no views, MARGIN sections, menu entries or settings pages. Lane 6A-B (the Features page) is feasible. Lane 6A-A has no registry-side contract yet, so the hosts have to be designed first.

## Findings

### Critical (must settle before implementation)
None. Nothing is defective today; the items below are blockers for the design.

### Important

1. **The registry cannot describe what the hosts need.**
   - File: `crates/stesura-core/src/features.rs`, lines 29-60.
   - `FeatureDescriptor` carries only `id`, `label`, `description`, `platforms` and `actions`.
   - Plan §6A and R-22 say lanes register "a view, a MARGIN section, a menu entry or a settings page through the 6A hosts". Nothing in core says which host a feature occupies.
   - Fix: keep core GTK-free and let the shell own the host contracts (see Spec Inputs). Do not add GTK types to descriptors. If a descriptor needs a hint, add a plain enum such as `Surface::{View, MarginSection, MenuEntry}`, validated by `validate`. Then extend `DefinitionFault`, `validate` and the tests together.

2. **`feature_actions::register` is one-shot, and enable/disable is a tear-down.**
   - File: `src/ui/feature_actions.rs`, lines 50-70.
   - The doc comment says a changed state needs `remove_action` plus an empty accelerator list, then a second `register`. No code does this.
   - The Features page toggles states at runtime (OPT-01), so the first toggle needs exactly this path.
   - Fix: add a paired `unregister` (or a returned handle with `uninstall`). `chapter_actions.rs:367` already does this with `ChapterActions::uninstall`. Test enable, disable, then enable again.

3. **Nothing reads a changed state in the UI, and the write path is unconfirmed.**
   - File: `src/ui/window.rs`, lines 49-52 and 90-91.
   - `Workspace.library_state` is a private, immutable snapshot read once at window build. On a read error it is `LibraryState::default()`, and the comment says "nothing is written over it".
   - `LibraryState::features_mut()` exists (`storage/library_state.rs:37`). I did not locate the save method, so I did not verify the write path.
   - A toggle needs a `RefCell` or `Cell` around the state, plus a visible rule for the unreadable-file case. The page should be read-only or show a message there, not silently fail.
   - `registry` and `library_state` are private to `window.rs`, so the Preferences code in a new module needs a narrow accessor.

4. **`window.rs` and `project_window.rs` are the contention points.**
   - `project_window.rs` is 515 lines and `window.rs` is 294. The 500-line complexity limit is per-file cyclomatic complexity, not lines, and I did not measure it.
   - `project_window.rs` already mixes breakpoints, placement, the status label, the menu button and the pane toggles.
   - Lane 6A-A adds a view stack, a MARGIN section host and menu groups there. Per AGENTS.md §2.2, do not grow it. Give each host its own module and file (see Spec Inputs).
   - Measure complexity before and after. If no tool is available, say so.

5. **MARGIN is a fixed box with no host.**
   - File: `src/ui/margin_pane.rs`, lines 44-80.
   - `MarginPane` hard-wires the heading, title and words labels. `refresh(title, words)` is its only API, and the F6 landing uses `root.set_focusable(true)`.
   - G-02 needs an ordered section list. Once sections can contain controls, the pane-level focus hack no longer holds.
   - Fix: keep the chapter title and word count as a built-in first section, and add `add_section(order, widget)` with a stable sort. The Margin heading should be visible only when needed, per the mockup. Test that with zero registered sections the pane is the same as today (R-23, MC-01).

6. **The main menu is two hard-wired sections.**
   - Files: `src/ui/project_window.rs`, lines 245-258, with accessors at 397-406; `src/ui/book_shell.rs`, lines 73-74 and 123-128.
   - `format_section()` and `chapter_section()` are named accessors, and `fill_menu` reads `SHORTCUTS` filtered by `Section`.
   - G-04 and the lanes need generic ordered sections that features can append to.
   - Fix: a small `MenuHost` that owns an ordered `Vec<(SectionId, gio::Menu)>` and appends the sections to `primary` in a fixed order. This keeps `fill_menu` reusable, and the table stays the label source.
   - Menu items for a disabled feature must be absent, not insensitive (FR-47, AGENTS §1).

7. **The row menu is built inside `book_pane.rs`, and its labels are hard-coded.**
   - File: `src/ui/book_pane.rs`, lines 411-481.
   - It is a flat `gio::Menu` of "Move up" and "Move down" bound to `book.move-up` and `book.move-down` (G-03, G-06).
   - Rename must reuse `chapter_actions.rs:316` (`RENAME_ACTION`) so the menu entry, the shortcut and the palette share one path (the existing comment at `book_pane.rs:458` says so).
   - Lane 6A-A owns the groups and lane 6A-C owns Rename and the labels, both in the same function. That is a real overlap (see Spec Inputs).
   - Two label sources already disagree: the menu says "Move up", while the shortcut table says "Move chapter up" and "Rename chapter".

8. **There is no Preferences surface.** `rg` finds no `PreferencesDialog` or `PreferencesWindow` and no `win.preferences` action. The Features page must be conditional: while `registry.descriptors().is_empty()`, the entry must not exist (FR-47, mockup 21). Per its README entry, mockup 21 is "Window and Features page 6A". Treat the list (names and descriptions from msgids) as the 6A part and the OPT-04 Page pane as 13. The registry already holds msgids, so the UI translates with `gettext(descriptor.label)`. `tests/test_catalogs.py` must still be able to see those strings; check how it treats a non-literal `gettext(x)` call.

### Suggestion

9. **Stale header comment.**
   - File: `src/ui/corner_status.rs`, lines 8-9.
   - It still says only tests call the module, but the window composes it (`project_window.rs:337`, `place_status`).
   - Fix: delete the stale note when 6A-C edits the file.

10. **Fixture-gated handler enum.**
    - File: `src/ui/feature_actions.rs`, lines 9-45.
    - `FeatureAction` is an empty enum without `fixture`. That compiles, but it is an unusual shape, and a real feature will have to edit this file.
    - It is a central switch (an OCP cost) and a shared file between feature lanes. Since `register` lives in the shell, a feature should supply `fn(&Context)` handlers. This is a candidate, not a requirement for 6A.

11. **Unreachable branch in `register`.**
    - File: `src/ui/feature_actions.rs`, lines 55-60.
    - The `else { continue }` silently skips an action with no handler, and a test covers it. For the new page, consider a `debug_assert!` so a missing handler is loud in dev.

## Existing patterns to follow

- A GTK-free core with msgids and no I/O, and the shell translating.
- A table-driven `validate` with named faults.
- Pair `install` with `uninstall`, as in `ChapterActions` and `NavigationActions`.
- Descriptor-iteration tests that are vacuous without the fixture, plus a `cfg(not(fixture))` test for the empty path.
- `Section`/`SHORTCUTS` as the single source of label and accelerator.

## What was done well

- `FeatureStates` keeps unknown IDs and writes them back unchanged. A newer build's setting survives an older one, and `an_unknown_feature_cannot_be_set_and_states_stay` pins it.
- `validate` covers ID syntax, duplicate IDs, duplicate action names and accelerator clashes with the shell table. The shell test `a_feature_cannot_take_a_shell_accelerator` ties it to the real table.
- `tests/test_features.py` enforces that Cargo features never enable each other. It gates the registry's no-peer-coupling rule in CI.

**Verdict: APPROVE WITH NOTES.** This is a pre-implementation assessment, so there is no diff to approve. The notes above are the design inputs.

## Spec Inputs

**Components and files affected**
- Core, with small changes: `crates/stesura-core/src/features.rs` (439 lines, mostly tests) and `features/fixture.rs`. Optional: a `Surface` hint plus `validate` rules.
- New shell modules, one per host, each with its own file:
  - a view-stack host and switcher (G-01);
  - a MARGIN section host (G-02);
  - a menu host for the main menu and the row-menu groups (G-03, G-04);
  - a Preferences window module with a Features page (G-05).
- Existing files touched:
  - `src/ui/window.rs`: the stack, `registry`, `library_state` accessors, and a possible Preferences action;
  - `src/ui/project_window.rs`: `format_section()` and `chapter_section()`, `primary` menu, and the narrow-margin placement of the status;
  - `src/ui/margin_pane.rs`;
  - `src/ui/book_pane.rs`, row menu;
  - `src/ui/book_shell.rs`, `fill_menu`;
  - `src/ui/accelerators.rs`, label table (566 lines);
  - `src/ui/feature_actions.rs`, `unregister`;
  - `src/ui/corner_status.rs`, short form, G-07.
- Smoke and golden: `src/ui/smoke/launch.rs` (it already finds the stack and checks `visible_child_name`), `src/ui/smoke.rs`, `tests/golden/smoke-en.txt` and `smoke-en-fixture.txt`, `tests/keyboard_smoke.py`, and the catalogs `po/*.po`.

**Lane ownership and overlap (my reading of plan §6A)**
- 6A-A hosts:
  - the stack and switcher host;
  - the MARGIN host (`margin_pane.rs`);
  - the menu host, including `book_pane.rs` grouping and `project_window.rs` sections.
- 6A-B Preferences:
  - the new Preferences module;
  - one action entry plus a menu entry (a main-menu item and a shortcut).
- 6A-C alignment:
  - labels in `accelerators.rs`, `book_pane.rs` and `po/`;
  - Rename in the row menu (`book_pane.rs`);
  - the short corner status (`corner_status.rs`, `project_window.rs::place_status`).
- Overlaps to settle:
  - `book_pane.rs` row-menu function: A (grouping) and C (Rename, labels). C is after A in the plan, so sequencing resolves it.
  - `project_window.rs`: A (menu sections) and C (status placement). Sequential again.
  - 6A-B vs 6A-A:
    - `window.rs` (the `Workspace` accessors and the Preferences entry) and the main menu (the Preferences item) overlap. The plan runs them in parallel, so the Preferences menu item must go through the 6A-A menu host. Either land the menu host skeleton first, or have B add the entry in a later commit.
    - `accelerators.rs` and `po/` are the plan's named shared files, and there is a clash risk on the Preferences shortcut.

**Patterns to follow**
- Descriptor msgids stay in core and the shell calls `gettext` on them, with no GTK in core.
- Each host gets its own module and a narrow API, such as `add_*` and `uninstall`.
- Absence, not disabled, for what does not exist (FR-47).
- Explicit control flow per AGENTS §2.1/2.3: do not hide failure routing in wrappers.
- Plain-value models that the tests can check without a display, as in `corner_status` and `margin_pane::MarginText`.

**Anti-patterns to avoid**
- Growing `project_window.rs` and `window.rs` instead of adding modules.
- A switch on feature names in a central file.
- A hidden global registry.
- A Features entry shown while no module exists.
- Using the fixture's untranslated msgids in a shipped path.

**Integration constraints**
- `register` and its inverse must be callable repeatedly.
- States must be mutable and persisted through `LibraryState`.
- Do not write over an unreadable `library.toml`.
- Keep core free of GTK.
- Keep `tests/test_features.py` green: no feature enabling another.
- The F6 region cycle must still reach MARGIN when it holds sections.
- Mockup 21 decides the composition of the Features page.

**Tech debt that blocks or complicates 6A**
- `project_window.rs` is large and multi-purpose (515 lines), and the per-file complexity limit is unmeasured. I could not check this, so measure it.
- Label divergence between `book_pane.rs`, `accelerators.rs` and `po/it.po` ("Move up" vs "Move chapter up").
- No `unregister`, no reactive states, no accessor for registry and state outside `window.rs`.
- The stale `corner_status.rs` header comment.

**Test coverage baseline**
- Core: strong. `features.rs` has about 12 unit tests (validation, platform filtering, the unknown-ID rule), and `library_state.rs` has round-trip, damaged-file and write-back tests.
- Shell:
  - `feature_actions.rs` has 3 tests, which are vacuous in a build without `fixture`.
  - The keyboard smoke covers the fixture accelerators, and `smoke-en-fixture.txt` is a separate golden.
  - `launch.rs` covers the stack by name only.
- Gaps to fill (all authored-test candidates, none run by me):
  - a host test that an empty MARGIN, menu or switcher shows nothing (R-23, MC-01);
  - the switcher being invisible with one view and visible with two;
  - Features page absent while there is no descriptor, and present with the fixture, including toggling and persistence;
  - disable and re-enable of the actions;
  - the row-menu group layout and the labels in EN and IT;
  - the short corner status at a narrow margin;
  - the smoke golden updated for every new line, and the Italian smoke.

**Reflection (proposed lessons for the caller to persist)**
- When assessing Stesura GTK shell milestones, check `project_window.rs` and `window.rs` first. They are the shared files for every host lane, and a new host needs its own module (AGENTS §2.2).
- This role cannot write the requested assessment file. Return the report inline and tell the caller to save it.