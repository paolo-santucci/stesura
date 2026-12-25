I did not write the report file. This role has no file-write grant and the harness says to return findings inline. Please save the report below to `/home/stesura-dev/stesura/docs/specs/sp-20261224-m6a-shell-hosts-mockup-alignment-assessment/shell-panes-review.md`.

This was a static review. I read `project_window.rs`, `book_shell.rs`, `margin_pane.rs`, `corner_status.rs`, the top of `window.rs`, the menu code in `book_pane.rs`, `feature_actions.rs` and the registry types in `features.rs`. I also read the plan's M6A section and gap map. I skimmed `manuscript_view.rs` (header only) and `shortcuts_dialog.rs` (function list only). Nothing was executed.

# Shell panes and project window: pre-implementation assessment for M6A

## Summary
The shell is cleanly built around pure, tested placement logic (`layout`, `placement`) and cloned widget handles, but it has no extension points. The view title, the MARGIN content, the two menus and the row menu are all hardcoded at their construction sites. 6A-A has to add the hosts without the three lanes colliding in `project_window.rs`, which today owns almost everything.

## Findings

### Critical
None. This is a pre-implementation review.

### Important

**I-1. `ProjectPage::new` is a 130-line constructor that owns every host the lanes must change.**
- `src/ui/project_window.rs` lines ~146-275 build the corner labels, the split views, the toggles, the main menu, the header and the breakpoint bin in one function.
- Lane A (view stack, menu groups), lane B (Preferences entry) and lane C (short status) would all edit this file and merge-conflict, which is the failure R-22 describes.
- It also breaks the ≤20-line function guideline and AGENTS.md section 2.2 (a new job gets a new module).
- Fix before adding anything:
  - Extract `main_menu.rs` (a `MainMenu` that owns the primary `gio::Menu`, its sections and the `MenuButton`).
  - Extract `corner.rs` (`Corner`, `DESK_LABEL_MARGIN`) and, if wanted, `pane_toggle`.
  - Keep `ProjectPage::new` as composition only. Do this as the first commit of 6A-A.

**I-2. The main menu is a fixed pair of sections and `book_shell` fills it by table lookup.**
- `project_window.rs` has two hardcoded `Section` menus ("Format", "Chapter") and public accessors `format_section()` and `chapter_section()`.
- `book_shell.rs:73-74` fills them with `fill_menu(..., Section::Format)` and `Section::Chapters`.
- G-04 needs sections that feature modules contribute to without editing this file. The mockup 12 groups are not yet mapped.
- The host should be an ordered registry of named sections. Something like `MainMenu::section(&self, id) -> &gio::Menu` creates the section on first use and keeps a declared order, with sections that are empty or have no registered entries dropped (MC-01).
- Items that have disappeared must not leave a stray separator or heading.
- Replace the two accessors with that one call. They are called from only one place, so the change is cheap.

**I-3. The registry has no UI contribution surface.**
- `FeatureDescriptor` carries only `id`, `label`, `description`, `platforms` and `actions` (`crates/stesura-core/src/features.rs:42-55`).
- `feature_actions::register` handles only GActions and accelerators. It dispatches through a closed, `fixture`-gated `enum FeatureAction`, so it is not an extension point.
- Mockup 21's Features page can be built from the descriptors that exist: label, description and enabled state from `FeatureStates`.
- Views, MARGIN sections and menu entries cannot come from the core descriptor. The core must stay GTK-free, so it can only name them with a static string such as a menu section id.
- Decide in the spec that a feature module registers through shell-side host calls at composition time. Do not extend `FeatureDescriptor` with GTK types.
- Spec Inputs need an explicit statement of who calls the host. Candidates are `window.rs` after `feature_actions::register`, and `BookShell::install` per book. The two have different lifetimes, and views and sections are per book.

**I-4. The `MarginPane` is a fixed three-label box.**
- `margin_pane.rs` holds `heading`, `title` and `words` and one `refresh(title, words)`. G-02 needs an ordered list of sections.
- The pane header comment ("holds no control for a feature that does not exist (FR-47)") is the invariant MC-01 must keep.
- The host should be a `MarginSections` container (ordered `Vec<(order_key, Section)>`) where the chapter title and word count become the first section. The `refresh` signature should not change, because `book_editor.rs` calls it.
- Section registration should take a small trait or a struct holding `widget()` and a title. That is a justified abstraction, since 7-E, 7-F and later lanes are real consumers.
- The root box is `focusable` so F6 lands in the pane (FR-49). Sections with their own controls change what F6 should land on, so resolve that in the spec.

**I-5. The view host does not exist, and the header centre is a plain `WindowTitle`.**
- `ProjectPage` puts the book content directly in the `OverlaySplitView` and `title` is an `adw::WindowTitle`.
- G-01 needs an `adw::ViewStack` and a switcher that appears only with a second view, mounted in the header centre.
- The breakpoint logic reads `self.title.set_subtitle(...)` for the compact status. With a switcher in the centre, the subtitle has no home, because `WindowTitle` and `ViewSwitcher` both claim `title_widget`.
- Resolve this in the spec before coding. A `GtkStack` of two header-centre children is the simplest option, but then the switcher lives inside `adw::ViewSwitcher` or similar.
- The scroller is exposed via `scroller()` and `header()` for `navigation_actions`. Moving the page into a stack page must keep those accessors working. `Chrome` in `book_shell.rs:62-65` takes `header` and `corner_status`.
- The existing window-level `gtk::Stack` in `window.rs` ("page_stack": library and project pages) is a different stack. Use clear names (`ViewHost`) to avoid confusion.

**I-6. The row menu is built inline in `book_pane.rs` and hardcodes its labels.**
- At lines ~427-430 the menu appends `gettext("Move up")` and `gettext("Move down")` straight to a `gio::Menu` in `install_reorder_controls`.
- The action group is local ("book.move-up"), while the keys go to window actions (`win.move-chapter-up`). The comment says the key, the menu entry and the command palette share one path.
- G-03 (groups) and G-06 (Rename) change this function. Rename already exists as a window action, per the "structure (new, move, split, merge, rename, delete)" smoke line. Check `chapter_actions.rs` for its action name.
- Add Rename as a menu item of the existing `win.` action, not as a new `book.` action. The row menu then needs a host (`RowMenu` with groups) that 7-F's "Move to Darlings" registers into.
- Also fix the function size: `install_reorder_controls` runs long and mixes action wiring, popover creation, gesture and shortcuts.
- `book_pane.rs` is 707 lines. The 500 limit is per-file aggregate complexity, not lines, but the file is large. Extract `row_menu.rs` as part of lane A so that lane C touches one small file for Rename.

**I-7. The 600 sp compact threshold is duplicated.**
- `COMPACT_BREAKPOINT_SP` is defined in both `project_window.rs` and `corner_status.rs`. The comment says "mirrors the private constant".
- `place_status` then fakes a width (`COMPACT - 1` or `COMPACT`) to feed the pure function.
- G-07 adds a second dimension: short form when the desk margin is narrow. This needs the real desk width, not the window width, because the margin depends on the page column and zoom (`sheet_geometry`).
- Do not add a third constant. Make `corner_status` own the threshold as `pub(super)` and let `project_window` import it. Then give `placement` or a new pure `status_form(desk_margin_sp, ...) -> StatusForm { Full, Short }` the width input.
- Lane C needs the desk margin from `manuscript_view` or `sheet_geometry`. Check what `ManuscriptView` already exposes before adding a getter. The header comment mentions margins re-read on size-allocate.
- Decide in the spec what counts as "narrow". Is it a width below which the label would overlap the sheet, or a fixed value? Mockup 01 should decide.

**I-8. A stale comment says the module is test-only.**
- The `// The window composition arrives in a later M6 task; until then only the tests call this module.` note at the top of `corner_status.rs` is false. `project_window.rs` imports `placement`, `CornerText` and `Placement`.
- Remove it when touching the file for G-07.

### Suggestion

**S-1. Magic numbers in the corner and the pane.** `margin_top(6)`, `margin_bottom(6)` and spacing `6`, `12`, `18` in `margin_pane.rs` and `Corner::new` bypass the `DESK_LABEL_MARGIN` constant and `style::margin`. `window.rs` already imports `super::style::margin`, so reuse it. Fix these as the sections are rebuilt, not as a separate change.

**S-2. `layout()` and `Observed` are only half exercised.** `Observed` is read by the smoke. `layout` covers panes overlay and status placement, so the new short-form decision belongs in the same pure function with its own tests.

**S-3. Per-book install and uninstall are asymmetric.**
- `BookShell::install` calls `fill_menu` on the persistent `ProjectPage` sections each time a book opens. The section code is new per book, so check whether `project_window` is rebuilt per book.
- `uninstall` removes actions but not menu entries, so verify that `ProjectPage` is rebuilt for each book (it is built in `BookEditor`, via `editor.page().project`).
- If it is, the lifetime of a registered section or view is one book. State this rule in the host docs.

## What was done well
- `layout()` and `placement()` are pure, GTK-free and boundary-tested (719 or 720 sp, 599 or 600 sp). The widget side only applies them, which is the pattern lane C should extend.
- The "no control for a feature that does not exist" rule is already written into `margin_pane.rs` and `feature_actions::register`, with a test that every offered action has a handler. MC-01 can build on that.
- The shortcut table (`accelerators.rs`, `Section`) is a single source for menu labels, accelerators and the shortcuts window, and it is validated in a test.

## Verdict
APPROVE WITH NOTES for starting 6A. Take I-1 and I-2 as the first commits of lane A.

## Lane ownership and overlap

| Lane | Files it should own | Overlap risk |
|---|---|---|
| 6A-A hosts | new `view_host.rs`, `main_menu.rs`, `margin_sections.rs`, `row_menu.rs`; edits to `project_window.rs`, `margin_pane.rs`, `book_pane.rs`, `book_shell.rs` | Highest. `project_window.rs` is shared by all three lanes. |
| 6A-B Preferences | new `preferences_window.rs`, `features_page.rs`; one line in `window.rs` (app action `app.preferences`) and one entry in the main menu host | Needs the `MainMenu` host from A for the entry. Needs `FeatureRegistry` and `FeatureStates` from `window.rs`, where `registry` is private to `Workspace`. |
| 6A-C alignment | `corner_status.rs`, `book_pane.rs` (labels, Rename), `po/*.po`, `accelerators.rs`, `shortcuts_dialog.rs` | Overlaps A on `book_pane.rs` and `project_window.rs` (status form) and with B on `po/` and `accelerators.rs`. `po/` and `accelerators.rs` are the only shared files allowed by the plan. |
| 6A-D check | `DEVELOPMENT.md` plus smoke captures | Depends on A to C. |

## Spec Inputs

**Components and files affected**
- `src/ui/project_window.rs` (515 lines): split first (I-1).
- `src/ui/book_shell.rs`: install and uninstall order, `fill_menu`.
- `src/ui/margin_pane.rs`: sections host.
- `src/ui/book_pane.rs` (707 lines): row menu and labels ("New chapter", "Move up", "Move down" are G-06 strings).
- `src/ui/corner_status.rs`: short form, threshold ownership.
- `src/ui/window.rs`: owns the feature registry and `library_state`; Preferences entry point. Also `src/ui/feature_actions.rs`, `src/ui/accelerators.rs`, `src/ui/shortcuts_dialog.rs`, `po/`.
- Not touched: `manuscript_view.rs` except possibly a desk-margin getter (check first).

**Patterns to follow**
- A pure decision function with boundary tests and a thin widget applier (`layout`).
- Cloned widget handles and a `Cell`, with no `RefCell` in the page.
- The shortcut table as the single source of labels and accelerators.
- Header capitalisation and gettext for every string. `tests/test_catalogs.py` fails on a hardcoded string.
- One responsibility per new module with its own file (AGENTS.md 2.2).

**Anti-patterns to avoid**
- Adding the hosts as more fields and accessors on `ProjectPage`.
- Duplicating width constants.
- Feature-specific code inside a host (the host must not know a sibling feature).
- Disabled or faked controls for absent features.
- Single-use helpers that hide early returns.

**Integration constraints**
- The core crate must stay GTK-free, so the registry can name a host slot only by string id.
- Hosts are per book, because `ProjectPage` is built per `BookEditor`. State this lifetime in the host docs.
- The compact breakpoint repeats the pane setters, because only the last matching breakpoint applies. A new breakpoint setter for the status form must repeat them too.
- A switcher in the header centre displaces the subtitle used by compact status (I-5).
- The `po/` catalogs and the shortcut table are merged one lane at a time.

**Tech debt that blocks or complicates**
- I-1 (monolithic constructor), I-2 (fixed menu sections), I-5 (the centre is a `WindowTitle`), I-6 (inline row menu), I-7 (duplicate constant), I-8 (stale comment).
- Bible CANON GAPs already noted in `project_window.rs`: the view switcher in the header centre, and the remembered 260 px pane width. The first is closed by this milestone.

**Test coverage baseline**
- Unit tests: `project_window` has 5 (pure `layout`), `corner_status` 11, `book_pane` 9, `margin_pane` 2 (text only). `book_shell` and `window` have none in the lines read.
- No unit test covers menu section building, the row menu contents or pane section order. They need GTK, so the smoke is the place.
- Smoke: `tests/golden/smoke-en.txt` has 11 lines, including "Continuous editor: panes, status and caret return" (`smoke/continuous_editor.rs`, 1568 lines) and the keyboard smoke. Check whether the keyboard smoke drives Shift+F10 on the row menu before relying on it for Rename.
- No existing test registers a test-only view, section or menu entry (MC-01). The plan needs these added, and `tests/golden/smoke-en.txt` and `smoke-en-fixture.txt` will change.
- Gap: no test that an empty host shows nothing. Gap: no recorded mockup comparison (G-08).
- Not run: lint, type-check and tests were not run (static review). I did not check whether the author's gates pass on `main`.

**Proposed lessons for the evolving-agent store (not persisted)**
- When a plan adds hosts or extension points to a GTK shell, first check whether the composition constructor already owns every slot. Here `ProjectPage::new` does, so the lanes would conflict on one file.
- A code-reviewer assessment task that asks for a report file cannot be written with this role's grants. Return the content inline.

Files read (absolute paths):
- `/home/stesura-dev/stesura/src/ui/project_window.rs`
- `/home/stesura-dev/stesura/src/ui/book_shell.rs`
- `/home/stesura-dev/stesura/src/ui/margin_pane.rs`
- `/home/stesura-dev/stesura/src/ui/corner_status.rs`
- `/home/stesura-dev/stesura/src/ui/book_pane.rs`
- `/home/stesura-dev/stesura/src/ui/window.rs`
- `/home/stesura-dev/stesura/src/ui/feature_actions.rs`
- `/home/stesura-dev/stesura/crates/stesura-core/src/features.rs`
- `/home/stesura-dev/stesura/docs/plans/lp-20261217-stesura-1-0-plan.md`