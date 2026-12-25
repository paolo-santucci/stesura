> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] Milestone 6A: Shell hosts and mockup alignment

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 6A
```

**Date**: 2026-12-24
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: <name, YYYY-MM-DD> · <name, YYYY-MM-DD>
**Status**: archived
**Archived-date**: 2026-12-24
**Plan ref**: `docs/plans/sp-20261224-m6a-shell-hosts-mockup-alignment-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section.
     Why does this work exist? What user or system problem does it solve?
     Be specific: who is affected, how often, what breaks or is missing.
     If parent_spec is set, ground this section in the parent's §1 and the
     relevant milestone's FRs — do not reinvent context. -->

**Parent grounding.** The parent spec (§1.1, D-11, D-12) records that the project window is built (BOOK and MARGIN panes, corner status, Go to, one Manuscript view) and that the owner approved the mockup set in `design/mockups/` on 2026-12-24. The plan's gap map compares the build at `0c66aed` with those mockups. This milestone closes G-01 to G-08 and delivers parent FR-36, FR-37, FR-38 and FR-30.

**Who is affected.** Two groups. The owner, who writes in the app and checks it against the mockups at owner checks 1 and 2, sees labels, a row menu and a corner status that differ from what was approved. The contributors of milestones 7 to 11 and 13 and 14 each need to add a view, a MARGIN section, a menu entry or a feature setting; today every one of them would edit the same shell files (`project_window.rs`, `book_pane.rs`, `accelerators.rs`, `po/`), which risk R-22 rates High.

**What is missing now** (assessment: `docs/specs/sp-20261224-m6a-shell-hosts-mockup-alignment-assessment/consolidated-inputs.md`):
- G-01: no view stack or switcher; the header centre is a `WindowTitle`.
- G-02: MARGIN shows the chapter title and word count and cannot host sections.
- G-03: the chapter row menu is one group with Move up and Move down; there is no Rename.
- G-04: the main menu has two fixed sections (Format, Chapter).
- G-05: no Preferences window or Features page; the feature registry only drives actions, once, at start, and has no `unregister`.
- G-06: labels read "New chapter", "Move up", "Move down", and differ between `book_pane.rs`, `accelerators.rs` and `po/it.po`.
- G-07: the corner status has no short form for a narrow desk margin.
- G-08: no screen has a recorded comparison with its mockup.

**Constraints from the assessment.** `ProjectPage::new` (about 130 lines, one field and getter per menu section) is the bottleneck, so it is split first (FR-01). Lane order is A (hosts) then C (alignment) on the shared files; B (Preferences) runs beside A and enters the main menu through the menu host. The launch smoke takes the first `GtkStack` it finds, and a second stack would turn it into a false pass (FR-36). A switcher in the header centre displaces the subtitle used by the compact corner status (FR-30). A control for a feature that does not exist is absent, never disabled (spec §5.3, FR-32).

**Scope boundary.**
- In scope: the five hosts (views, MARGIN sections, row-menu groups, main-menu sections, Preferences pages) as empty, registrable seams (FR-01 to FR-33 cover them with their rules); the Features page built from the registry; header-capitalisation labels in English and Italian; Rename in the row menu; the short corner status; the keyboard, shortcuts-window, smoke and golden changes these need; the first recorded mockup check of mockups 01, 02, 03, 08, 09, 12, 21 and 23 to 28.
- Out of scope, assigned to later milestones by the gap map: the Notes, Outline and Darlings views and the visible switcher (M7, M8); the MARGIN sections themselves and Move to Darlings (M7, M14); Page Kind…, the split button and the other page kinds (M13); Export Chapter… (M15); the "today" count and the full 15-module Features list with groups (M14); the General, Page and Shortcuts pages of Preferences (M13); Find and Replace, onboarding and the bookshelf (M13). Changing the data model, the on-disk format or the core crate beyond what registration needs is also out.

Requirement groups: structure FR-01; view host FR-02 to FR-06; MARGIN FR-07 to FR-11; row menu FR-12 to FR-14; main menu FR-15 to FR-16; Preferences FR-17 to FR-23; labels and Rename FR-24 to FR-27; corner status FR-28 to FR-31; absence, registration and keyboard FR-32 to FR-37; mockup check FR-38 to FR-40.

**Vision alignment.** Bet B2 (every optional feature is a module, off by default) is served by hosts that show nothing for absent modules. No non-goal is touched (no plugin loading: NG1 holds because modules are compiled in and registered by id). No conflict.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | The project page constructor delegates the main menu, the corner status and the host slots to separate modules, and the split alone leaves the smoke output unchanged. | Must |
| FR-02 | The project window hosts a view stack into which a view registers by id and order, and the Manuscript view registers through the same host. | Must |
| FR-03 | While one view is registered the header centre shows the book title as an `AdwWindowTitle` and no view switcher or switcher bar exists. | Must |
| FR-04 | When a second view is registered a view switcher appears in the header centre, and below `breakpoint.compact` it moves to a bottom switcher bar. | Must |
| FR-05 | Each registered view can be selected by keyboard, and no selection action exists for a view that is not registered. | Should |
| FR-06 | Returning to the Manuscript view restores the caret, the selection and the scroll position it had on leaving. | Should |
| FR-07 | MARGIN hosts an ordered list of sections registered by id, with the chapter title and word count kept as its header. | Must |
| FR-08 | MARGIN sections appear in the bible order: Cards, Placeholders, Darlings from this chapter, then the chapter notes page link. | Must |
| FR-09 | A MARGIN with no registered section shows no heading, empty list or placeholder row below its header. | Must |
| FR-10 | The F6 region cycle reaches the MARGIN pane when it holds at least one section. | Must |
| FR-11 | A registration belongs to one open book window and is removed when that window closes, so nothing registered for one book appears in the next. | Should |
| FR-12 | The chapter row menu is built from ordered groups of entries, registered by id and order, with a separator between groups. | Must |
| FR-13 | The chapter row menu opens by secondary click, long press, Menu key and Shift+F10, and holds the groups Rename, then Move Up and Move Down. | Must |
| FR-14 | The chapter row menu has no Page Kind…, Export Chapter… or Move to Darlings entry while the feature behind it does not exist. | Must |
| FR-15 | The main menu is built from ordered sections registered by id and order, and the existing Format and Chapter sections register through the same host. | Must |
| FR-16 | The main menu shows no empty section and no entry for a feature that does not exist. | Must |
| FR-17 | A Preferences window shows a Features page with one `AdwSwitchRow` per registered module, using its translated label and one-line description. | Must |
| FR-18 | The Preferences menu entry and its action exist only while at least one Preferences page has content, so with no module compiled neither exists. | Must |
| FR-19 | Switching a module row on or off registers or removes its actions at once and stores its state in `library.toml`. | Must |
| FR-20 | Toggling a module keeps the states of feature ids the build does not know unchanged in `library.toml`. | Must |
| FR-21 | When the state cannot be saved the switch returns to its stored position and an error is shown. | Should |
| FR-22 | The Preferences window accepts further pages registered by id and order without a change to its own file. | Should |
| FR-23 | Preferences opens by keyboard with Ctrl+, from the project window and closes with Esc, returning the caret to where it was. | Must |
| FR-24 | Every button and menu label of the shell uses header capitalisation in English, such as New Chapter, Move Up and Move Down. | Must |
| FR-25 | The Italian catalog carries each changed label in Italian title style, with the same msgid set as the English source. | Must |
| FR-26 | A label shown in a menu, in the shortcut table and in the shortcuts window has one source, so the three never differ. | Should |
| FR-27 | The chapter row menu offers Rename, which starts renaming that row's chapter, commits on Enter and keeps the old title on Esc. | Must |
| FR-28 | When the desk margin is narrower than the right corner label, the label drops the book total and keeps the save state. | Must |
| FR-29 | The right corner label returns to its full form when the desk margin is wide enough again. | Must |
| FR-30 | In the compact layout the corner status stays in the header subtitle with a view switcher present, and the short form does not change it. | Must |
| FR-31 | The short corner status stays in the polite live region, and a save error is announced at once. | Should |
| FR-32 | With no optional module compiled, no switcher, MARGIN section, menu entry, row-menu entry or Preferences entry appears for a feature that does not exist. | Must |
| FR-33 | A test-only view, MARGIN section, main-menu entry, row-menu entry and module register through their hosts with no change to any host source file. | Must |
| FR-34 | Every action this milestone adds is reachable by keyboard alone and has a step in the keyboard smoke. | Must |
| FR-35 | The shortcuts window lists every action this milestone adds and none for an absent feature. | Must |
| FR-36 | The smoke run finds the Manuscript content stack by an explicit name, so a second stack cannot let a check pass on the wrong widget. | Must |
| FR-37 | The smoke output reports the registered views, the MARGIN sections, the menu sections and the Preferences entry, and the English, fixture and Italian goldens match it. | Should |
| FR-38 | Each delivered screen of mockups 01, 02, 03, 08, 09, 12, 21, 23, 24, 25, 26, 27 and 28 is captured from a real run of the build at the mockup's window size and state. | Must |
| FR-39 | `DEVELOPMENT.md` records one result per mockup, as matches, deviation fixed, `CANON GAP` with its decision, or not delivered yet with its phase, and states the means of capture. | Must |
| FR-40 | Every deviation found by the check is fixed or logged as a `CANON GAP`, and a comparison not made is recorded as not made. | Must |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

Traceability: FR-01, FR-02 to FR-33 trace to parent FR-36 (G-01 to G-05); FR-24 to FR-31 to FR-37 (G-06, G-07); FR-34 to FR-35 to FR-30; FR-36 and FR-37 to FR-36 and FR-38; FR-38 to FR-40 to FR-38 (G-08).

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Accessibility | Each new control has an accessible name and is operable without a pointer. | Keyboard smoke steps cover 100 % of the new actions; 0 new controls lack an accessible name in the smoke tree dump. |
| NFR-02 | Localization | No new user string is hardcoded or untranslated, in English or Italian. | `tests/test_catalogs.py` reports 0 failures; the Italian smoke with `--expect-locale it` passes. |
| NFR-03 | Maintainability | Hosts open to registration and closed to edits, each in its own file with a narrow interface. | 0 host source files change when a test-only module registers; `ProjectPage::new` body at most 60 lines [ASSUMED]; per-file aggregate cyclomatic complexity under 500 (AGENTS 2.6), or disclosed as unmeasured. |
| NFR-04 | Performance | Hosts add no work to typing and little to opening a book window. | 0 host callbacks per keystroke; window construction with 20 registered test entries is at most 50 ms slower at p95 than without [ASSUMED]. |
| NFR-05 | Responsiveness | Feature toggling takes effect at once. | Switch toggle to menu and action update at most 100 ms p95 on a synthetic book [ASSUMED]. |
| NFR-06 | Data safety | Settings writes keep existing atomic, conflict-checked storage. | 0 writes to `library.toml` when Preferences opens; 0 unknown feature ids lost across 100 toggles in tests. |
| NFR-07 | Canon compliance | New chrome follows the design bible tokens and components. | 0 literal colours or pixel sizes in new GTK code outside the token module; widgets match bible §6.1, §6.2, §6.3, §6.9 names. |
| NFR-08 | Quality gates | All gates of AGENTS section 5 pass on the exact candidate commit. | Gates green on the exact SHA; core test count not lower than at base commit; each changed golden file diffed by hand once. |
| NFR-09 | Flow | Renaming from the row menu does not need a pointer. | Rename starts in at most 2 key presses after the menu opens, and the menu opens with 1 key chord (Shift+F10) [ASSUMED]. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

Decisions of this section are numbered **HD-01** to **HD-14** (host decisions), so that they do not collide with the parent's D-01 to D-12. Widget names follow the design bible (§6.1, §6.2, §6.3, §6.9) and the libadwaita 1.9 API the build already enables (`adw` feature `v1_9` in `Cargo.toml`).

### 4.1 Components involved

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `src/ui/project_window.rs` (`ProjectPage`) | Existing, split | Composition only: split views, header (`AdwHeaderBar`), `AdwToolbarView`, breakpoints, `layout()`. Loses `format_section()`, `chapter_section()` and the corner code (FR-01, HD-01). No host accessor is added to it. |
| `src/ui/project_window/main_menu.rs` | New (moved code) | `MainMenu`: the primary `GtkMenuButton` (`open-menu-symbolic`, widget name `main-menu`) whose model is a `MenuHost` built on the main-menu slots (FR-15). |
| `src/ui/project_window/corner.rs` | New (moved code) | `Corner` pair (desk `GtkLabel` and pane-footer twin), placement application, compact subtitle, polite announcements; lane C adds the short form (FR-28 to FR-31). |
| `src/ui/hosts.rs` | New | `BookHosts` (cloned handles of the four per-book hosts), `HostItem`, `HostError`, `Owner` and the string-addressed `register(slot, item)` dispatcher; `remove_owner` (FR-11, FR-33, HD-03). |
| `src/ui/hosts/slots.rs` | New, GTK-free | The slot ids and canonical orders of bible §6.1, §6.3, §6.9 and mockups 08, 12, 21: view order, MARGIN order, main-menu sections, row-menu groups, Preferences pages, the view accelerators (HD-04). |
| `src/ui/hosts/ordered.rs` | New, GTK-free | `Ordered<T>`: the ordered, id-unique list with owner removal that the view, MARGIN, menu and Preferences hosts share (a data-structure utility, AGENTS 2.3; four consumers). |
| `src/ui/hosts/view_host.rs` | New | `ViewHost`: an `AdwViewStack` (widget name `view-host`) with `AdwViewSwitcher` in the header centre and `AdwViewSwitcherBar` at the bottom, both created only from the second view; pure `view_chrome(count, compact)` (FR-02 to FR-06, FR-30). |
| `src/ui/hosts/margin_host.rs` | New | `MarginHost`: the ordered section list below the MARGIN header; hidden while empty (FR-07 to FR-09). |
| `src/ui/hosts/menu_host.rs` | New | `MenuHost`: a `gio::Menu` of ordered sections, each section an ordered list of entries; empty sections are not linked. One module, two instances: the main menu and the chapter row menu (FR-12, FR-15, FR-16). |
| `src/ui/margin_pane.rs` | Existing | Keeps its header (heading, chapter title, word count; `refresh` unchanged) and owns the `MarginHost` container below it; root stays focusable for F6 (FR-07, FR-10). |
| `src/ui/book_pane.rs` | Existing | Loses the inline row menu, the local `book` action group, `move_up`/`move_down` and `set_move_sensitivity` (assessment I-6, finding 2). |
| `src/ui/book_pane/row_menu.rs` | New (moved and rewritten code) | `RowMenu`: the `GtkPopoverMenu` of the chapter row, opened by secondary click, long press (`GtkGestureLongPress`), Menu and Shift+F10; targets the row first (caret moves there), then opens; model is a `MenuHost` on the row-menu slots (FR-13, FR-27). |
| `src/ui/book_page.rs` | Existing | Builds the page parts, then `BookHosts` from the hosts the parts return, and keeps it as field `hosts` (HD-02). |
| `src/ui/book_shell.rs` | Existing | Registers the shell's own entries through the hosts (Format, Chapter, row-menu Move Up/Move Down, then Rename in lane C) from the shortcut table, replacing `fill_menu`; installs the view actions; lane B adds the window contributions hook (HD-08). |
| `src/ui/accelerators.rs` | Existing, shared | Single source of labels (FR-26): header-capitalised labels (lane C), the `win.preferences` entry with `<Primary>comma` (lane B), a capitalisation test and a digit-accelerator test (HD-12). |
| `src/ui/corner_status.rs` | Existing | Owns `COMPACT_BREAKPOINT_SP` and `DESK_LABEL_MARGIN` once (I-7); adds `CornerForm`, `corner_form()` and `CornerText::right_short`; drops the stale header note (I-8) (lane C). |
| `src/ui/book_editor.rs` | Existing | Lane C: its existing `connect_layout_changed` listener also hands the desk margin to the corner (one call). |
| `src/ui/preferences.rs` | New | `Preferences`: window-level page host; builds an `AdwPreferencesDialog` on each open from pages registered by id and order; `has_content()` (FR-17, FR-18, FR-22, FR-23). |
| `src/ui/preferences/features_page.rs` | New | The Features page: one `AdwPreferencesGroup` "Optional Features" with one `AdwSwitchRow` per compiled descriptor (title and subtitle from its msgids); absent when no descriptor is offered (FR-17, FR-19 to FR-21). |
| `src/ui/feature_state.rs` | New | `FeatureState`: the registry, the `LibraryState` behind a `RefCell`, the registered `FeatureActions`; `set()` orders save, actions and per-book contributions; `contribute()` (FR-19 to FR-21, HD-09). |
| `src/ui/feature_actions.rs` | Existing | `register` returns a `FeatureActions` handle; `FeatureActions::unregister` removes exactly those actions and clears their accelerators (HD-09). The closed `FeatureAction` enum stays (not a host in FR-33; see HD-10). |
| `src/ui/feature_modules.rs` and `src/ui/fixture_module.rs` (`fixture` only) | New | The composition list of shell-side module contributions, keyed by feature id; the fixture module registers a test view, MARGIN section, main-menu entry and row-menu entry through `BookHosts::register` (FR-33, HD-10). |
| `src/ui/window.rs` | Existing | `page_stack` gets the widget name `page-stack` (lane A); `Workspace` replaces `registry` and `library_state` with `Rc<FeatureState>` and `Preferences`, installs `win.preferences` only when `has_content()` (lane B). |
| `src/ui/shortcuts_dialog.rs`, `src/ui/navigation_actions.rs` (`show_shortcuts` only) | Existing | The `AdwShortcutsDialog` lists only entries whose action exists on the window, plus extra rows (offered feature actions, view actions) (FR-35, lane B). |
| `src/ui/smoke/launch.rs`, new `src/ui/smoke/hosts.rs` and `src/ui/smoke/preferences.rs`, `src/ui/smoke/keyboard.rs` | Existing and new | Name-based stack lookup (FR-36); host and Preferences scenarios; a `menu` report line for the keyboard smoke (HD-11). |
| `tests/keyboard_smoke.py`, `tests/golden/smoke-en.txt`, `tests/golden/smoke-en-fixture.txt`, `src/ui/smoke/locale_check.rs`, `po/` | Existing | Menu counts derived from the report; new steps; new golden lines; Italian checks of the changed labels (FR-34, FR-37, FR-25). |
| `crates/stesura-core` | Unchanged | No change: `FeatureDescriptor`, `FeatureStates` and `Library::save_library_state` already give what 6A needs (OQ-02, HD-05). |

<!-- CANON GAP (FR-27, OQ-03): bible §6.3 lists Rename in the row menu but does not name its editor, and the §7.3 row of FR-27 says "the row enters edit mode". Decision proposed (HD-07): Rename runs the existing win.rename-chapter, whose editor is the RenamePopover anchored to the chapter head on the page (M6 FR-29, EC-23), opened for the row's chapter after the caret moves there. An inline row editor would be a second rename path. sp-qa aligns the FR-27 row; the owner confirms at the mockup check of 08. -->
<!-- CANON GAP (FR-15, OQ-10): mockup 12 shows only the Page, view, output and application groups; the build keeps its Format and Chapter sections with their headings, ranked between the view group and the output group (HD-04). -->
<!-- CANON GAP (FR-28, OQ-05): bible §6.2 short form is "1,240 today · Saved"; until the "today" count (M14) the short form is the save state alone. -->
<!-- CANON GAP (OQ-18): mockup 12 shows Keyboard Shortcuts and About Stesura in the main menu; adding them would break FR-32's "no extra main-menu entry" in a build without modules, so they stay out of 6A and the check records the deviation. -->

### 4.2 Component interactions

How a book window is assembled (lane A) and how the hosts are filled (lanes A, B, C):

```mermaid
flowchart TD
    BP["book_page.rs: BookPage::build"] --> PW["ProjectPage::new"]
    PW --> MM["MainMenu (MenuHost, main-menu slots)"]
    PW --> VH["ViewHost (AdwViewStack view-host)"]
    PW --> CO["corner.rs (Corner pair)"]
    BP --> MP["MarginPane (MarginHost)"]
    BP --> BKP["BookPane (RowMenu: MenuHost, row-menu slots)"]
    BP --> BH["BookHosts: views, margin, main_menu, row_menu"]
    BS["BookShell::install"] -->|"shell entries from SHORTCUTS"| BH
    WS["Workspace (window.rs)"] -->|"contribute hook (lane B)"| BS
    FS["FeatureState"] -->|"enabled modules: feature_modules.rs"| BH
    WS --> PR["Preferences (window level)"]
    PR --> FP["features_page.rs"]
    FP -->|"set(id, on)"| FS
```

Toggling a module on the Features page (lane B, FR-19 to FR-21):

```mermaid
sequenceDiagram
    participant Row as AdwSwitchRow
    participant FP as features_page
    participant FS as FeatureState
    participant Lib as Library (core)
    participant FA as FeatureActions
    participant BH as BookHosts (open book)
    Row->>FP: notify active (on)
    FP->>FS: set(id, true, ctx)
    FS->>FS: candidate = clone of state
    FS->>FS: candidate.features_mut().set(registry, id, true)
    FS->>Lib: save_library_state(&mut candidate)
    alt saved
        Lib-->>FS: Ok
        FS->>FS: state = candidate
        FS->>FA: old.unregister(window, app)
        FS->>FA: register(window, app, registry, states, GnomeDesktop)
        FS->>BH: module.install(hosts) or remove_owner(Feature(id))
        FS-->>FP: Ok
    else refused (ExternalChange, InvalidRegistry, Io)
        Lib-->>FS: Err(error)
        FS-->>FP: Err(error)
        FP->>Row: set_active(stored) with the handler blocked
        FP->>FP: toast with error_text::message(error)
    end
```

### 4.3 Data flow

**Book window assembly (lane A).** `BookPage::build` creates the BOOK pane, the MARGIN pane, the banner and the manuscript view, then calls `ProjectPage::new`, which returns `(ProjectPage, ShellHosts { views, main_menu })`. `ProjectPage::new` registers the Manuscript view itself (id `manuscript`, owner `Shell`, order 0, focus target the text view). `BookPage` joins `ShellHosts` with `MarginPane::host()` and `BookPane::row_menu_host()` into `BookHosts`, held in its `hosts` field. `BookShell::install` then registers, from the shortcut table only: the Format and Chapter sections of the main menu, the row-menu group `order` (Move Up, Move Down) and, in lane C, the group `edit` (Rename). It installs the view actions of the view host on the window. On close, `BookShell::uninstall` removes the view actions; the hosts die with the `ProjectPage` and `BookPage` of that book (FR-11 holds by construction, HD-02).

**Labels (FR-26).** A label is read from one place: `ShortcutEntry::label`. The main menu and the row menu get `MenuEntry::label = entry.label`; the shortcuts dialog reads the same function; the pane toggles' tooltips read the table entry of `win.toggle-book-pane` and `win.toggle-margin-pane` (lane C removes the duplicate msgids "Show or hide the Book pane" and "Show or hide the book pane").

**Header centre and corner status (FR-03, FR-04, FR-30).** The compact breakpoint handler of `ProjectPage` sets its `compact` cell, calls `ViewHost::set_compact` and re-runs the corner placement, in that order. `view_chrome(count, compact)` decides the centre: the `AdwWindowTitle` (book title, and in compact the corner subtitle) or the `AdwViewSwitcher`, and whether the `AdwViewSwitcherBar` is revealed. The subtitle therefore always has a home in compact.

**Short corner status (lane C, FR-28, FR-29).** `BookEditor`'s existing layout listener (`ManuscriptView::connect_layout_changed`) passes the free desk width at the right of the visible sheet (from `sheet_rects()` and the viewport width) to `ProjectPage::set_desk_margin(px)`. `set_status` measures the natural width of the full right label once per text change and keeps it in a `Cell`. `corner_form(desk_margin_px, full_px)` chooses Full or Short; the desk label shows `right` or `right_short`. The pane footer and the compact subtitle always use the full text. Announcements stay in `announce` and are not tied to the form (FR-31).

**Feature state (lane B).** At window build, `FeatureState::new` reads `library.toml` once (a read error gives the default state and the existing stderr message; nothing is written over the file). Toggling follows the sequence of 4.2. Opening a book calls the contribute hook: the Preferences entry (when `Preferences::has_content()`) in `main-menu.app` and each enabled module's contributions.

### 4.4 Decisions

- **HD-01 Split first, as a pure move (FR-01, decision a).** The first commit of lane A moves code only: `Corner`, `DESK_LABEL_MARGIN`, `place_status`'s label half and `announce` to `project_window/corner.rs`; the primary menu, its button and its two sections to `project_window/main_menu.rs` (still with two fixed sections in that commit). `project_window.rs` becomes a directory-style module (`project_window.rs` plus `project_window/`, as `edit_bridge/` already is). Its stdout must equal both goldens and `cargo test` counts must not drop; the second commit replaces the fixed sections with the `MenuHost`. Target: `ProjectPage::new` body at most 60 lines (NFR-03).
- **HD-02 Hosts are per book (OQ-14).** Every host lives in the `ProjectPage`, `MarginPane` or `BookPane` of one `BookEditor`, which is rebuilt per opened book, so a registration ends with its window content. There is no global registry. Only `Preferences` and `FeatureState` are window-level, because feature states are library-level.
- **HD-03 Registration by string id and order (decision b).** Each item carries `id` (unique in its host), `owner` and `order: u32`; a host sorts by `(order, insertion sequence)`. Typed calls (`ViewHost::add`, `MarginHost::add`, `MenuHost::add(section, entry)`) serve the shell; `BookHosts::register(slot, item)` resolves a slot id such as `"row-menu.order"` for feature modules and rejects an unknown slot or a mismatched item without changing any host (FR-33).
- **HD-04 Canonical orders live in `hosts/slots.rs`, not in the hosts.** The table is canon data (bible and mockups) and changes only with an owner-approved canon change. Main menu: `page` 100 (heading "Page"), `view` 200, `format` 300 (heading "Format"), `chapter` 400 (heading "Chapter"), `output` 500, `app` 900. Row menu (mockup 08): `edit` 100 (Rename, later Page Kind…), `order` 200 (Move Up, Move Down), `export` 300, `darlings` 400. Views: manuscript 0, notes 100, outline 200, darlings 300. MARGIN (bible §6.3, FR-08): cards 100, placeholders 200, darlings 300, notes-link 400; any other id gets `UNRANKED = u32::MAX` and sorts last by insertion (OQ-11). Preferences: general 100, page 200, features 300, shortcuts 400. The "Page" heading is a msgid now (translated) but is never shown until a `page` entry exists.
- **HD-05 The core names no slot in 6A (OQ-02).** `FeatureDescriptor` is unchanged. If a later milestone needs the core to declare where a module appears (for example for Android), it adds `&'static str` slot ids from this table, never GTK types.
- **HD-06 Absence by construction (FR-09, FR-16, FR-18, FR-32).** An empty MARGIN host hides its container; an empty menu section is not linked into the root `gio::Menu`; the switcher and its bar are not in the widget tree below two views; `win.preferences` and its menu entry are registered only when a Preferences page has content. Row-menu Move Up and Move Down carry the `gio` attribute `hidden-when = "action-disabled"`, so the first row has no Move Up and the last no Move Down (OQ-06).
- **HD-07 Row menu on window actions (finding 2).** The row menu uses `win.rename-chapter`, `win.move-chapter-up`, `win.move-chapter-down`, whose sensitivity `ChapterActions` already keeps; the `book` action group goes. Because the actions work on the caret's chapter and the panes have no selection of their own (bible §6.1), opening the menu on a row first activates that row (the same path as `row_activated`), then pops up at the row. Rename keeps the existing popover (CANON GAP above).
- **HD-08 Lanes, file ownership and merge order (decision c).** See 4.5.
- **HD-09 Unregister and reactive state (decision e).** `feature_actions::register` returns `FeatureActions { names: Vec<&'static str> }`; `unregister` calls `remove_action` and `set_accels_for_action(name, &[])` for exactly those names and is safe to call twice. "Reactive" means explicit calls in one owner, not signals: `FeatureState::set` saves first, and only after a successful save swaps the state, re-registers actions and updates the open book's hosts. No observer list, no event bus.
- **HD-10 Module contributions are composition data.** `feature_modules.rs` holds `MODULES: &[ModuleUi { feature_id, install: fn(&BookHosts) -> Result<(), HostError> }]`, one line per compiled module, as the core's `COMPILED` does. A module registers with owner `Feature(id)`; turning it off is `remove_owner`. The `FeatureAction` handler enum stays in 6A: it is not one of the five hosts of FR-33, and replacing it is recorded as follow-up debt (OQ-16).
- **HD-11 Smoke stays name-based (decision d).** See 4.6.
- **HD-12 One label source (decision f).** Every menu label is `ShortcutEntry::label`; a host never takes a string literal from a caller for a table action. Lane C changes the labels in the table only, and a unit test in `accelerators.rs` checks header capitalisation of every entry of the Format and Chapters sections and of `win.preferences` (HIG: capitalise every word except articles, coordinating conjunctions and prepositions of three letters or fewer, unless first or last). Proposed labels: Rename, New Chapter, Move Up, Move Down, Split Chapter, Merge With Previous Chapter, Delete Chapter, Strikethrough, Flush Paragraph, Poetry, Body Paragraph, Preferences. Tooltips and sentences (the pane toggles) are exempt.
- **HD-13 View accelerators.** While two or more views exist, `ViewHost` installs `win.show-view` (string parameter, the view id) and sets `<Primary>1` … `<Primary>9` on `win.show-view::<id>` by position; with fewer than two views the action and accelerators are removed. A test asserts that `SHORTCUTS` uses none of these, and the feature-action clash test adds them to the reserved set.
- **HD-14 Preferences focus return (FR-23).** `Preferences::present` records the window's focus widget before presenting the `AdwPreferencesDialog` and grabs it back on `closed`, so the caret returns even if libadwaita's own focus restoration changes.

### 4.5 Lanes, file ownership and merge order (HD-08)

| Lane | Owns (creates or edits) | Shared, merged one lane at a time |
|------|-------------------------|-----------------------------------|
| 6A-A hosts | `project_window.rs` and `project_window/{main_menu,corner}.rs` (split), `hosts.rs` and `hosts/*`, `margin_pane.rs`, `book_pane.rs` and `book_pane/row_menu.rs`, `book_page.rs`, `book_shell.rs` (entries, view actions), `window.rs` (one line: `page-stack` name), `smoke/launch.rs`, `smoke/hosts.rs`, `smoke.rs`, `smoke/keyboard.rs` (menu line) | `po/` ("Manuscript", "Page" headings), `tests/keyboard_smoke.py` (`menu_steps` rewrite), both goldens |
| 6A-B Preferences | `preferences.rs`, `preferences/features_page.rs`, `feature_state.rs`, `feature_actions.rs`, `feature_modules.rs`, `fixture_module.rs`, `shortcuts_dialog.rs`, `navigation_actions.rs` (`show_shortcuts` only), `smoke/preferences.rs`; after A merges: `window.rs` (`Workspace`), `book_lifecycle.rs` and `book_shell.rs` (contribute hook) | `accelerators.rs` (`win.preferences`), `po/`, `tests/keyboard_smoke.py` (Preferences and test-view steps, `ACTIONS`), goldens |
| 6A-C alignment | `corner_status.rs`, `project_window/corner.rs`, `project_window.rs` (constants import, `set_desk_margin`, toggle tooltips from the table), `book_editor.rs` (one call), `book_shell.rs` (Rename entry), `smoke/locale_check.rs` | `accelerators.rs` (labels, tests), `po/`, `tests/keyboard_smoke.py` (row-menu Rename step) |
| 6A-D check | `DEVELOPMENT.md` checkpoint; an optional capture script (`tests/mockup_capture.py`) if one is written | none |

Merge order: **A first.** B develops in parallel from the start on files A does not touch (Preferences, feature state, feature actions, shortcuts dialog), and adds its `window.rs`, `book_lifecycle.rs` and `book_shell.rs` wiring, the main-menu entry and its smoke steps only in a final commit after rebasing on A: the Preferences entry goes through the main-menu host (`main-menu.app`), never through a field of `ProjectPage`. **C starts after A merges.** B and C then merge in either order; the second rebases, regenerates `po/stesura.pot` with `sh po/update-pot.sh` rather than hand-merging it, and re-runs `tests/test_catalogs.py`. **D runs after B and C merge.** The split commit of A is a pure move. The plan names only `accelerators.rs` and `po/` as shared; this design adds `tests/keyboard_smoke.py` and the two golden files to the one-lane-at-a-time list, because three lanes add steps or lines there (append-only per lane, with `menu_steps` rewritten by A alone).

### 4.6 Smoke and golden effects (HD-11, decision d)

- **`find_stack` goes.** `window.rs`'s `page_stack` calls `set_widget_name("page-stack")`; `launch.rs` finds it with its existing `find_named` and `and_downcast::<gtk::Stack>()` and panics when the name is absent (FR-36). A pre-order "first `GtkStack`" search is unsafe because the tree also holds the Go to popover's `gtk::Stack` and the view host. The view host is found the same way, by the name `view-host` (an `AdwViewStack`, which is not a `GtkStack` subclass).
- **Goldens.** The split (HD-01) changes no line. Lane A adds `smoke/hosts.rs`, called right after `launch::run()`, which prints one line in both goldens, after the Launch line: `Shell hosts: views, MARGIN sections and menus register by id and order, and nothing shows while empty`. Lane B adds `smoke/preferences.rs` right after it: in `smoke-en.txt` `Preferences: absent with no optional module`; in `smoke-en-fixture.txt` `Preferences: the Features page switches the fixture module and keeps unknown ids`. Each golden change is reviewed by hand once (NFR-08). The Italian smoke gains checks of the changed labels in `locale_check.rs` (lane C), with no golden of its own.
- **`MENU_DOWNS` goes.** In the keyboard report mode, `smoke/keyboard.rs` connects the `show` signal of the popover of the button named `main-menu` (and of the row menu) and reports `menu <action>[!],…`: the items in display order, `!` marking a disabled or hidden one. `keyboard_smoke.py` computes the Down count of an action as its index among the enabled items of the last `menu` line, which matches today's literals (Format 0 to 6, then Rename 7, New Chapter 8, Move Up 9, Split Chapter 10). Reordering, grouping or adding entries then needs no edit of the script. `ACTIONS` gains `win.preferences` (B) and `win.show-view` (B, with the fixture view). `REGION_FOCUS_NAMES` is unchanged: the MARGIN root stays the F6 target.
- **Test-only registrations.** `smoke/hosts.rs` (compiled without features) registers test items directly in the hosts of a built window: two views (switcher present, then absent after `remove_owner`), a MARGIN section with an unranked id (last), a main-menu entry in an empty section (section linked, then unlinked) and a row-menu entry; it registers at `"no-such-host"` and checks the error and the unchanged hosts. Its labels are plain id constants, never user text, and the file must pass `tests/test_catalogs.py` unchanged (the gate is not widened). The fixture module (lane B) gives the binary-level test view, section and entries for the keyboard and shortcuts checks when the `fixture` feature is enabled in `library.toml`.

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

### 5.1 New or changed API endpoints

Stesura has no network API; its contracts are crate-internal Rust interfaces between the shell modules. They are defined here before any implementation (contract-first). Visibility is `pub(in crate::ui)` unless noted; every public item gets Rustdoc with `# Errors` where it returns `Result` (AGENTS 2.1).

**`hosts/slots.rs` (GTK-free)**

```rust
/// Who registered an item; removal by owner is how a module turns off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner { Shell, Feature(&'static str) }

/// One section of a menu host, in canonical order.
pub struct Slot { pub id: &'static str, pub order: u32, pub heading: Option<fn() -> String> }

pub const VIEW_HOST: &str = "view";
pub const MARGIN_HOST: &str = "margin";
pub const MAIN_MENU_HOST: &str = "main-menu";     // slot ids: "main-menu.<section>"
pub const ROW_MENU_HOST: &str = "row-menu";       // slot ids: "row-menu.<group>"
pub const MAIN_MENU: &[Slot];  // page 100 "Page", view 200, format 300 "Format", chapter 400 "Chapter", output 500, app 900
pub const ROW_MENU: &[Slot];   // edit 100, order 200, export 300, darlings 400
pub const VIEW_ORDER: &[(&str, u32)];        // manuscript 0, notes 100, outline 200, darlings 300
pub const MARGIN_ORDER: &[(&str, u32)];      // cards 100, placeholders 200, darlings 300, notes-link 400
pub const UNRANKED: u32 = u32::MAX;
pub const PREFERENCES_ORDER: &[(&str, u32)]; // general 100, page 200, features 300, shortcuts 400
pub const VIEW_ACCELERATORS: &[&str];        // "<Primary>1" … "<Primary>9"
/// The canonical order of `id` in `table`, or UNRANKED.
pub fn order_of(table: &[(&str, u32)], id: &str) -> u32;
```

**`hosts/ordered.rs` (GTK-free)**

```rust
pub trait Keyed { fn id(&self) -> &'static str; fn owner(&self) -> Owner; fn order(&self) -> u32; }
pub struct Ordered<T: Keyed> { /* items sorted by (order, insertion sequence) */ }
impl<T: Keyed> Ordered<T> {
    pub fn new() -> Self;
    /// # Errors
    /// `HostError::DuplicateId(id)` when an item with that id is present; nothing changes.
    pub fn insert(&mut self, item: T) -> Result<usize /* position */, HostError>;
    /// Removes every item of `owner` and returns them in their former order.
    pub fn remove_owner(&mut self, owner: Owner) -> Vec<T>;
    pub fn iter(&self) -> impl Iterator<Item = &T>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}
```

**`hosts.rs`**

```rust
#[derive(Debug, PartialEq, Eq)]
pub enum HostError {
    /// The slot id names no host or no section of a menu host.
    UnknownSlot(String),
    /// The id is already registered in that host (or menu section).
    DuplicateId(&'static str),
    /// The item kind does not fit the slot (a view sent to a menu slot).
    WrongKind { slot: String },
}
pub enum HostItem { View(ViewItem), MarginSection(MarginSection), MenuEntry(MenuEntry) }

/// The hosts of one book window. Cloning shares them.
#[derive(Clone)]
pub struct BookHosts { pub views: ViewHost, pub margin: MarginHost, pub main_menu: MenuHost, pub row_menu: MenuHost }
impl BookHosts {
    /// Resolves `slot` ("view", "margin", "main-menu.<section>", "row-menu.<group>") and adds `item`.
    /// # Errors
    /// `UnknownSlot`, `WrongKind` or `DuplicateId`; no host changes on error.
    pub fn register(&self, slot: &str, item: HostItem) -> Result<(), HostError>;
    /// Removes everything `owner` registered in the four hosts and returns the count.
    pub fn remove_owner(&self, owner: Owner) -> usize;
    /// Ids per host and section in display order, for the smoke and tests.
    pub fn describe(&self) -> HostsReport;
}
pub struct HostsReport { pub views: Vec<&'static str>, pub margin: Vec<&'static str>,
                         pub main_menu: Vec<(&'static str, Vec<&'static str>)>,
                         pub row_menu: Vec<(&'static str, Vec<&'static str>)> }
```

**`hosts/view_host.rs`**

```rust
pub struct ViewItem {
    pub id: &'static str, pub owner: Owner, pub order: u32,
    pub title: fn() -> String,          // switcher label, a literal gettext call
    pub icon: &'static str,             // symbolic icon name
    pub widget: gtk::Widget,            // the page of the AdwViewStack
    pub focus: Option<gtk::Widget>,     // grabbed when the view is shown again (FR-06)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum Centre { Title, Switcher }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct ViewChrome { pub centre: Centre, pub bottom_bar: bool }
/// count < 2: (Title, false); count >= 2 and not compact: (Switcher, false); count >= 2 and compact: (Title, true).
pub fn view_chrome(count: usize, compact: bool) -> ViewChrome;

#[derive(Clone)] pub struct ViewHost { /* AdwViewStack "view-host", lazily created switcher and bar */ }
impl ViewHost {
    pub fn new(header: &adw::HeaderBar, toolbar: &adw::ToolbarView, title: &adw::WindowTitle) -> Self;
    pub fn stack(&self) -> &adw::ViewStack;
    /// # Errors
    /// `DuplicateId`. The switcher and the bar enter the tree when the count reaches two.
    pub fn add(&self, item: ViewItem) -> Result<(), HostError>;
    /// Shows Manuscript first when the visible view is removed; the switcher and the bar
    /// leave the tree when the count drops below two.
    pub fn remove_owner(&self, owner: Owner) -> usize;
    pub fn set_compact(&self, compact: bool);
    /// win.show-view and its accelerators, only while count >= 2; re-run on every add or removal.
    pub fn install_actions(&self, window: &adw::ApplicationWindow, app: &adw::Application);
    pub fn uninstall_actions(&self, window: &adw::ApplicationWindow, app: &adw::Application);
    pub fn shortcuts(&self) -> Vec<ExtraShortcut>;  // one row per view while count >= 2
    pub fn ids(&self) -> Vec<&'static str>;
}
```

**`hosts/margin_host.rs`**

```rust
pub struct MarginSection { pub id: &'static str, pub owner: Owner, pub order: u32,
                           pub heading: fn() -> String, pub widget: gtk::Widget }
#[derive(Clone)] pub struct MarginHost { /* the vertical box below the MARGIN header */ }
impl MarginHost {
    pub(in crate::ui) fn new(container: &gtk::Box) -> Self;  // container hidden while empty
    /// # Errors
    /// `DuplicateId`.
    pub fn add(&self, section: MarginSection) -> Result<(), HostError>;
    pub fn remove_owner(&self, owner: Owner) -> usize;
    pub fn ids(&self) -> Vec<&'static str>;
}
// margin_pane.rs: MarginPane::host(&self) -> &MarginHost; refresh(title, words) unchanged.
```

**`hosts/menu_host.rs`**

```rust
pub struct MenuEntry {
    pub id: &'static str, pub owner: Owner, pub order: u32,
    pub label: fn() -> String,            // ShortcutEntry::label for every table action (HD-12)
    pub action: &'static str,             // "win.rename-chapter"
    pub target: Option<&'static str>,     // string action target, if any
    pub hide_when_disabled: bool,         // gio "hidden-when" = "action-disabled"
}
#[derive(Clone)] pub struct MenuHost { /* root gio::Menu + Ordered sections from a &'static [Slot] */ }
impl MenuHost {
    pub fn new(slots: &'static [Slot]) -> Self;
    pub fn model(&self) -> &gio::Menu;
    /// Links the section into the root, in slot order, when it gets its first entry.
    /// # Errors
    /// `UnknownSlot(section)` when the slots have no such section; `DuplicateId` within the section.
    pub fn add(&self, section: &str, entry: MenuEntry) -> Result<(), HostError>;
    /// Unlinks every section left empty.
    pub fn remove_owner(&self, owner: Owner) -> usize;
    pub fn sections(&self) -> Vec<(&'static str, Vec<&'static str>)>;  // linked sections only
}
/// The table entry of `action` as a MenuEntry of the shell, labelled from the table.
/// # Panics
/// When `action` is not in the table: a programmer error caught by every debug run and the tests.
pub fn table_entry(table: &[ShortcutEntry], action: &'static str, order: u32, hide_when_disabled: bool) -> MenuEntry;
```

**`project_window.rs`, `project_window/main_menu.rs`, `project_window/corner.rs`**

```rust
pub struct ShellHosts { pub views: ViewHost, pub main_menu: MenuHost }
impl ProjectPage {
    /// Registers the Manuscript view (id "manuscript", owner Shell, order 0) before returning.
    pub fn new(book_title: &str, book: &BookPane, margin: &MarginPane, banner: &SaveBanner,
               page: &impl IsA<gtk::Widget>) -> (Self, ShellHosts);
    // removed: format_section(), chapter_section()
    // kept: widget, scroller, header, corner_status, visible_status, set_book_title,
    //       set_status, announce, toggle_book, toggle_margin, observed
    pub fn set_desk_margin(&self, px: i32);   // lane C
}
pub struct MainMenu { /* GtkMenuButton "main-menu" + MenuHost(MAIN_MENU) */ }
impl MainMenu { pub fn new() -> Self; pub fn button(&self) -> &gtk::MenuButton; pub fn host(&self) -> &MenuHost; }
// book_pane.rs: BookPane::row_menu_host(&self) -> &MenuHost   (RowMenu in book_pane/row_menu.rs)
// book_page.rs: BookPage { …, pub hosts: BookHosts }
```

**`corner_status.rs` (lane C, GTK-free)**

```rust
pub const COMPACT_BREAKPOINT_SP: u32 = 600;   // the only definition (I-7)
pub const DESK_LABEL_MARGIN: i32 = 12;        // moved from project_window.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum CornerForm { Full, Short }
/// Short when desk_margin_px < full_label_px + 2 * DESK_LABEL_MARGIN; strict, so equality keeps Full.
pub fn corner_form(desk_margin_px: i32, full_label_px: i32) -> CornerForm;
pub struct CornerText { pub left: String, pub right: String,
                        pub right_short: String /* the save state label alone until M14 */ }
```

**`feature_actions.rs`, `feature_state.rs`, `feature_modules.rs` (lane B)**

```rust
/// The actions one register call added; dropping it removes nothing.
pub struct FeatureActions { names: Vec<&'static str> }
pub fn register(window: &adw::ApplicationWindow, app: &adw::Application, registry: &FeatureRegistry,
                states: &FeatureStates, platform: Platform) -> FeatureActions;
impl FeatureActions {
    /// Removes exactly the registered actions and clears their accelerators; a second call does nothing.
    pub fn unregister(&self, window: &adw::ApplicationWindow, app: &adw::Application);
}

pub struct ToggleContext<'a> { pub library: &'a Library, pub window: &'a adw::ApplicationWindow,
                               pub app: &'a adw::Application, pub hosts: Option<&'a BookHosts> }
pub struct FeatureState { /* registry, RefCell<LibraryState>, RefCell<FeatureActions>, platform */ }
impl FeatureState {
    /// Reads library.toml; on error keeps the default state and returns the error for the caller to report.
    pub fn new(library: &Library, window: &adw::ApplicationWindow, app: &adw::Application)
        -> (Rc<Self>, Option<stesura_core::Error>);
    pub fn registry(&self) -> &FeatureRegistry;
    pub fn enabled(&self, id: &str) -> bool;
    /// Saves first; only after Ok swaps the state, re-registers the actions and updates the open book's hosts.
    /// # Errors
    /// `UnknownFeature`, `ExternalChange`, `InvalidRegistry`, `Serialization`, `Io` from the core;
    /// the stored state, the actions and the hosts are unchanged.
    pub fn set(&self, id: &str, enabled: bool, ctx: &ToggleContext<'_>) -> Result<(), stesura_core::Error>;
    /// Installs the contributions of every enabled compiled module.
    /// # Errors
    /// The first `HostError`; what that module already added is removed again.
    pub fn contribute(&self, hosts: &BookHosts) -> Result<(), HostError>;
}

pub struct ModuleUi { pub feature_id: &'static str, pub install: fn(&BookHosts) -> Result<(), HostError> }
pub const MODULES: &[ModuleUi];   // #[cfg(feature = "fixture")] fixture_module::UI
```

**`preferences.rs`, `preferences/features_page.rs` (lane B)**

```rust
pub struct PreferencesPageItem { pub id: &'static str, pub order: u32, pub title: fn() -> String,
                                 pub icon: &'static str, pub build: Rc<dyn Fn() -> adw::PreferencesPage> }
pub struct Preferences { /* RefCell<Ordered<PreferencesPageItem>> */ }
impl Preferences {
    pub fn new() -> Self;
    /// # Errors
    /// `DuplicateId`.
    pub fn add_page(&self, page: PreferencesPageItem) -> Result<(), HostError>;
    pub fn has_content(&self) -> bool;   // true iff at least one page is registered
    /// Builds a new AdwPreferencesDialog from the pages, presents it over the window, returns the focus on close.
    pub fn present(&self, parent: &adw::ApplicationWindow);
    pub fn page_ids(&self) -> Vec<&'static str>;
}
/// The Features page, or None when the registry offers no descriptor on GnomeDesktop (no module compiled).
pub fn features_page(state: &Rc<FeatureState>, ctx: FeaturesContext) -> Option<PreferencesPageItem>;
```

**`shortcuts_dialog.rs` (lane B) and `accelerators.rs` (lanes B and C)**

```rust
pub struct ExtraShortcut { pub label: String, pub accelerator: &'static str, pub section: Section }
/// Lists the table entries whose action is present, then the extra rows, grouped by section.
/// # Errors
/// `SectionsFault` as today.
pub fn build(table: &[ShortcutEntry], extras: &[ExtraShortcut], is_present: &dyn Fn(&str) -> bool)
    -> Result<adw::ShortcutsDialog, SectionsFault>;

// New SHORTCUTS entry (lane B):
// action "win.preferences", accelerators ["<Primary>comma"], Scope::Window, label "Preferences", Section::General
// Changed labels (lane C): see HD-12. No action name changes.
```

**GTK actions (window scope).** New: `win.preferences` (no parameter; only while `Preferences::has_content()`), `win.show-view` (string parameter, view id; only while two or more views exist). Reused in the row menu: `win.rename-chapter`, `win.move-chapter-up`, `win.move-chapter-down`. Removed: the pane-local `book.move-up` and `book.move-down`.

**Error cases across the contracts.** Registration: `UnknownSlot`, `DuplicateId`, `WrongKind`; each leaves every host unchanged. For a shell entry it is a programmer error (debug assertion plus a test); for a module it is logged with `glib::g_warning!` and the module is skipped, so one faulty module cannot stop a book from opening. Toggling: the core errors listed under `FeatureState::set`, shown as an `AdwToast` through `error_text::message`, never dropped (AGENTS 2.5).

### 5.2 Data model changes

```
File: library.toml (schema_version 1)
  no change: [features] keeps one boolean per feature id; unknown ids are written back unchanged (core)

In-memory (shell only):
~ Workspace.registry: FeatureRegistry        (moved into FeatureState; private field, no external consumer)
~ Workspace.library_state: LibraryState      (moved into FeatureState as RefCell<LibraryState>)
+ Workspace.features: Rc<FeatureState>
+ Workspace.preferences: Preferences
- ProjectPage.format_section / chapter_section  (removed; replaced by MainMenu's MenuHost)
- book_pane State.move_up / move_down and the book.* actions  (removed; win.* actions)
+ BookPage.hosts: BookHosts

Migration: none (no persisted format changes)
Backfill:  no
Downtime:  none
```

The removed and moved fields are private to `src/ui`; their only callers (`book_shell.rs`, `book_pane.rs`, `window.rs`) change in the same lane, so no consumer breaks.

### 5.3 Events / Messages (if applicable)

No event bus is introduced (HD-09). The GTK signals this feature connects:

```
Event: notify::active on a Features-page AdwSwitchRow
Producer: features_page.rs          Consumer: FeatureState::set
Ordering: one at a time on the GTK main thread; the revert on error runs with the handler blocked
Idempotency: setting a flag to its stored value saves unchanged bytes (the core skips the rewrite)

Event: adw::Breakpoint apply / unapply (breakpoint.compact)
Producer: ProjectPage               Consumers: ViewHost::set_compact, then the corner placement
Ordering: compact cell first, then view chrome, then corner, in one handler
Idempotency: both appliers are pure functions of (count, compact) and (width side, panes)

Event: ManuscriptView layout changed (existing listener)
Producer: manuscript_view.rs        Consumer: ProjectPage::set_desk_margin (lane C)
Ordering: last value wins; no queue
Idempotency: re-applying the same margin changes nothing

Event: AdwViewStack notify::visible-child
Producer: ViewHost                  Consumer: ViewHost (grabs the shown view's focus target)

Event: show on the main-menu and row-menu popovers (keyboard report mode only)
Producer: GtkPopoverMenu            Consumer: smoke/keyboard.rs, prints "menu <action>[!],…"
```

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

UI states are named by the bible section and the widget that shows them (the bible has no state-ID vocabulary such as `Component/state`).

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | **Empty: one view** (every build of 6A without the fixture module enabled). | Bible §6.1 "One view only": the header centre is the `AdwWindowTitle` with the book title; no `AdwViewSwitcher` or `AdwViewSwitcherBar` is in the widget tree; `win.show-view` does not exist and Ctrl+1 does nothing (FR-03, FR-05). |
| EC-02 | **Empty: MARGIN with no section.** | The MARGIN header (heading, chapter title, word count) shows as today; the section container is hidden, with no heading, separator, empty list or placeholder row (FR-09). F6 still lands on the pane root when MARGIN is open (FR-10). |
| EC-03 | **Empty: a menu section with no entry** (main menu `page`, `view`, `output`, `app` in a build without modules). | The section is not linked into the root `gio::Menu`: no heading, no separator (FR-16). The main menu shows exactly Format and Chapter, as today. |
| EC-04 | **Empty: no module compiled.** | `features_page` returns None, `Preferences::has_content()` is false, so `win.preferences` and the `main-menu.app` entry do not exist; Ctrl+, does nothing and prints nothing (FR-18, FR-23, FR-32). The shortcuts dialog does not list Preferences (presence filter). |
| EC-05 | **Row menu on the first or last row, or on a one-chapter book.** | Move Up is hidden on the first row and Move Down on the last (`hidden-when = "action-disabled"`, OQ-06); on a one-chapter book the order group shows nothing, and the menu must show no stray separator. The hosts smoke checks this; if `GtkPopoverMenu` draws an empty section's separator, the row menu re-registers the order group on each sensitivity change instead (fallback, same contract). |
| EC-06 | **Row menu opened on a row that is not the caret's chapter** (secondary click, long press, or Shift+F10 on a focused row). | The row is activated first (caret moves there, BOOK highlights it, MARGIN follows), then the menu opens at the row; Rename and the moves then act on that chapter (HD-07). |
| EC-07 | **Rename from the row menu, then Esc or an empty title.** | The existing `RenamePopover` opens for that chapter with the title selected. Esc closes it, the title and the library stay unchanged, and the caret returns (NAT-04). An empty title is the existing untitled rule of `validate_title`, not a refusal; a title with a control character keeps the popover open with the error text (M6 EC-23). |
| EC-08 | **Error: a toggle cannot be saved** (read-only library, `library.toml` changed outside Stesura, damaged file, lock or rename failure). | `save_library_state` returns the error and changes nothing; `FeatureState` keeps the stored state, the actions and the hosts as they were; the `AdwSwitchRow` returns to its stored position with its handler blocked, so it does not toggle twice; an `AdwToast` shows `error_text::message` (FR-21). The external bytes are never overwritten (NFR-06). |
| EC-09 | **Error: `library.toml` unreadable at start.** | The window opens with all modules off (default state), the existing stderr message is printed, Preferences opens (the page exists). A toggle then fails with `InvalidRegistry` or `ExternalChange` as in EC-08; nothing is written over the file. |
| EC-10 | **Error: a module registers at an unknown slot, a mismatched slot or a duplicate id.** | `HostError` is returned, no host changes, the error is logged with `g_warning!` and that module's other contributions are removed again (all or nothing per module); the book still opens (FR-33). A shell entry with the same fault fails a debug assertion and the unit tests. |
| EC-11 | **Error: a save error while the short corner form shows.** | The desk label switches to "Not saved" (short form keeps the save state); the polite live region announces it once at once; the save banner of bible §6.8 appears and is not replaced (FR-31). |
| EC-12 | **Concurrency: two Stesura processes on one library toggle features.** | The library lock serialises writers; the second write sees changed bytes and fails with `ExternalChange` (EC-08); the refused process re-reads `library.toml`, refreshes its switches and actions to the disk state and says so in the toast, never overwriting. The lock may block the main thread while the other process writes (a few milliseconds for a small file); this is recorded, not hidden. |
| EC-13 | **Concurrency: a module is switched off while its view is shown, or while its menu entry's popover is open.** | `remove_owner` first shows Manuscript and focuses the text view (caret, selection and scroll unchanged), then removes the view; the switcher and its bar leave the tree if one view remains. A `gio::Menu` change updates an open popover live; an entry removed while shown simply disappears. |
| EC-14 | **Concurrency: a toggle while no book is open, or while a book is closing.** | Only actions change; `ctx.hosts` is None. The next opened book reads the current states through the contribute hook. A book in the middle of `close_book` is no longer `current`, so its hosts are not touched. |
| EC-15 | **Concurrency: rapid toggles of one switch.** | Each `notify::active` runs `FeatureState::set` to completion on the main thread before the next is processed; actions are unregistered before they are registered again, so a name is never added twice. |
| EC-16 | **Returning to Manuscript from another view (fixture view).** | The caret, selection and scroll are those it had: the text view and its scroller are never rebuilt, only hidden; the text view takes the focus (FR-06). |
| EC-17 | **Compact layout with two views.** | Bible §6.1: the switcher moves to the revealed `AdwViewSwitcherBar` and the header centre shows the `AdwWindowTitle` with the corner status as subtitle, in the full form (FR-30). Growing past 600 sp restores the switcher in the centre and an empty subtitle. |
| EC-18 | **Short corner form at the boundary.** | Exactly `full_label_px + 2 × DESK_LABEL_MARGIN` of desk margin keeps the full form (strict comparison); one pixel less gives the short form; the left label never moves (FR-28, FR-29). |
| EC-19 | **Zoom or window width changes while the short form shows.** | The layout listener passes the new desk margin; the form follows with no jump of the left label; opening the MARGIN pane moves the right label to the pane footer in its full form (bible §6.2). |
| EC-20 | **Preferences closed with Esc, or the window closed while Preferences is open.** | Esc closes the `AdwPreferencesDialog` and the focus widget recorded at open takes the focus again (HD-14). Closing the window closes the dialog with it; the close guard of the open book runs unchanged. |
| EC-21 | **Fixture module enabled in `library.toml` in a `fixture` build.** | The test view, MARGIN section, main-menu entry and row-menu entry appear through `BookHosts::register` with owner `Feature("fixture")`; the switcher becomes visible; switching the module off in Preferences removes all four. |
| EC-22 | **Unknown feature ids in `library.toml`.** | Kept and written back unchanged on every toggle (core `FeatureStates`), never shown as rows (FR-20). |
| EC-23 | **Keyboard smoke against a regrouped or longer menu.** | Down counts come from the `menu` report line, so a new section, entry or hidden item changes no literal in `tests/keyboard_smoke.py`; an action absent from the line fails the step with its name (HD-11). |
| EC-24 | **A second `GtkStack` or `AdwViewStack` in the tree** (view host, Go to popover). | The launch smoke resolves the page stack by its name `page-stack` only; a renamed or missing stack fails the run instead of passing on another widget (FR-36). |

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

**Status of every box below: authored in this spec, not written and not executed.** A box is ticked only when the test exists and its run is observed (AGENTS section 2). "Unit" here means a test that needs no display: `cargo test --locked --workspace` (GTK-free code and `gio::Menu`, which is GLib only) and the Python tests under `tests/`. Widget behaviour needs a display and lives in the `--smoke` scenarios of 7.2, because the GTK code of this repository is exercised by the smoke run only. Tags in brackets name the FR, EC and NFR the test covers.

**`src/ui/hosts/ordered.rs` (`Ordered<T>`, GTK-free)**
- [ ] `Ordered::insert` — items with (id, order) a=20, b=10, c=10 inserted in the order a, b, c iterate as b, c, a (ties keep insertion order) and the returned positions are 0, 0, 1. [FR-02, FR-07, FR-08, FR-12]
- [ ] `Ordered::insert` failure path — inserting an id already present returns `DuplicateId(id)`, `len()` and the iteration order are unchanged, and a same-id item of another owner is also refused. [EC-10, FR-02, FR-33]
- [ ] `Ordered::remove_owner` — with items of `Owner::Shell` and `Owner::Feature("fixture")` interleaved, removing `Feature("fixture")` returns exactly those items in their former order and leaves the Shell items in place; a second call returns an empty vector; on an empty list it returns an empty vector without panic. [FR-11, EC-13]
- [ ] `Ordered` unranked tail — two items at `UNRANKED` (u32::MAX) sort after every ranked item and keep their insertion order; `is_empty()` is true only before the first insert and after the last removal. [OQ-11, FR-08, FR-09]

**`src/ui/hosts/slots.rs` (GTK-free)**
- [ ] `order_of` — returns the table rank for a known id and `UNRANKED` for an unknown id and for the empty string; a table lookup is case-sensitive. [FR-08]
- [ ] `MARGIN_ORDER` — ranks are cards < placeholders < darlings < notes-link and strictly increasing (bible 6.3 order). [FR-08]
- [ ] `VIEW_ORDER` — manuscript has the lowest rank (0) and the ranks are strictly increasing in the order manuscript, notes, outline, darlings. [FR-02]
- [ ] `MAIN_MENU` and `ROW_MENU` slot tables — slot ids are unique within each table, orders are strictly increasing, and the order is page, view, format, chapter, output, app (main menu) and edit, order, export, darlings (row menu); the headings of `format` and `chapter` are the gettext strings "Format" and "Chapter" and `page` has a heading, while `view`, `output` and `app` have none. [FR-12, FR-13, FR-15]
- [ ] `PREFERENCES_ORDER` — contains general, page, features, shortcuts in that rank order, so a page registered at order 100 or less precedes Features. [FR-22]
- [ ] `VIEW_ACCELERATORS` — holds nine distinct strings `<Primary>1` to `<Primary>9`; none of them appears in `SHORTCUTS` and none is in the reserved set of `feature_actions` (extends `a_feature_cannot_take_a_shell_accelerator`). [FR-05, HD-13]

**`src/ui/hosts/view_host.rs` (`view_chrome`, pure)**
- [ ] `view_chrome` — (0, false), (1, false) and (1, true) give `Title` with no bottom bar; (2, false) and (9, false) give `Switcher` with no bottom bar; (2, true) and (9, true) give `Title` with the bottom bar; the function never panics for count 0. [FR-03, FR-04, FR-30, EC-01, EC-17]

**`src/ui/hosts/menu_host.rs` (`MenuHost` over `gio::Menu`, no display)**
- [ ] `MenuHost::add` — the first entry of a section links the section into `model()` at its slot position; `model().n_items()` equals the number of linked sections; a menu with no entry has 0 items (no heading, no separator slot). [FR-16, EC-03]
- [ ] `MenuHost::add` ordering — entries of one section sort by (order, insertion); sections registered in the order output, format, chapter appear in slot order format, chapter, output; a section heading from the slot table is set as the section `label` attribute only for slots that have one. [FR-12, FR-15]
- [ ] `MenuHost::add` failure paths — an unknown section id returns `UnknownSlot(section)`, a duplicate entry id within a section returns `DuplicateId`, and in both cases `sections()` and `model()` are equal to their state before the call. [EC-10, FR-33]
- [ ] `MenuHost::remove_owner` — removing the owner of the only entry of a section unlinks the section (the item count drops by one and `sections()` no longer lists it), a section that still holds a Shell entry stays linked, and the returned count equals the removed entries. [FR-16, FR-11, EC-13]
- [ ] `MenuEntry` attributes — an entry with `hide_when_disabled: true` carries the attribute `hidden-when` = `action-disabled`, one with `false` does not; `target` becomes the string action target; the action name and label are those given. [FR-13, EC-05]
- [ ] `table_entry` — for every action of `SHORTCUTS` the entry label equals `ShortcutEntry::label` for that action and the entry action equals the table action; for an action not in the table it panics (`#[should_panic]` with the action name in the message). [FR-26, HD-12]

**`src/ui/corner_status.rs` (GTK-free)**
- [ ] `corner_form` boundary — with `full_label_px` = 200: margin 224 gives `Full` (equality keeps Full), margin 223 gives `Short`, margin 0 and a negative margin give `Short`, margin 10000 gives `Full`; with `full_label_px` = 0 a margin of 24 gives `Full` and 23 gives `Short`. [FR-28, FR-29, EC-18]
- [ ] `corner_form` overflow — `full_label_px` = `i32::MAX` and `i32::MIN` return without overflow panic (`Short` for MAX at any margin below it). [FR-28]
- [ ] `CornerText::right_short` — for each of the three save states (saved, saving, failed) it equals the save-state label alone: it contains no digit and no word count, is not empty, differs between saved and failed, and `left` is identical to the `left` of the full form. [FR-28, OQ-05, EC-11]
- [ ] `CornerText` compact subtitle — the subtitle still joins the full `left` and the full `right` in compact placement whatever the form (extends `subtitle_joins_both_corners`). [FR-30]
- [ ] `corner_status` constants — `COMPACT_BREAKPOINT_SP` is 600 and `DESK_LABEL_MARGIN` is 12 (the existing `breakpoints_are_strict_lower_bounds` and `placement_is_header_subtitle_below_600_sp` keep passing unedited, which shows the single definition is the one in use). [FR-28, FR-30]

**`src/ui/accelerators.rs` (GTK-free)**
- [ ] `header_capitalisation` test helper and its table test — the helper accepts "New Chapter", "Move Up", "Move Down", "Merge With Previous Chapter", "Delete Chapter", "Split Chapter" and "Preferences"; it rejects "New chapter", "Move up", "Merge with previous chapter" and an all-lower label; a three-letter preposition inside a label ("of", "in") is accepted lower-case but not as the first or last word. Every entry of the Format and Chapters sections and `win.preferences` passes it. Tooltips of the pane toggles are exempt. [FR-24, HD-12]
- [ ] `SHORTCUTS` — contains one `win.preferences` entry with accelerator `<Primary>comma`, `Scope::Window` and `Section::General`; `the_shipped_table_is_valid` still passes (no duplicate, no text-view clash); no entry uses `<Primary>1` to `<Primary>9`. [FR-23, FR-05, OQ-07]
- [ ] `SHORTCUTS` labels — the labels of `win.rename-chapter`, `win.new-chapter`, `win.move-chapter-up` and `win.move-chapter-down` are "Rename", "New Chapter", "Move Up" and "Move Down", and no label of the table is empty. [FR-24, FR-26, FR-27]
- [ ] `every_action_of_the_specification_is_present` — updated to expect `win.preferences`; `every_action_has_a_label_and_an_accelerator_or_a_menu_entry` still passes. [FR-23]

**`src/ui/preferences.rs` (page registry only, no dialog built)**
- [ ] `Preferences::has_content` — false on `Preferences::new()`, true after one `add_page`; `page_ids()` lists pages by `PREFERENCES_ORDER` rank (general before features), an unranked id last. [FR-18, FR-22]
- [ ] `Preferences::add_page` failure path — a second page with an id already registered returns `DuplicateId`, `page_ids()` is unchanged, and the first page's `build` closure is not called by either call. [FR-22]

**`src/ui/error_text.rs` and core state (error safety, data safety)**
- [ ] `error_text::message` for `ExternalChange`, `InvalidRegistry`, `Serialization` and `Io` (with a path inside) — each gives a non-empty translated sentence that contains no filesystem path, no library directory name, no "library.toml" byte content and no Rust type name (security-baseline rule 4). Extend the existing tests only if one for these variants is absent. [FR-21, EC-08]
- [ ] `stesura-core` `FeatureStates` and `Library::save_library_state` — 100 alternating toggles of one known id on a `library.toml` that also holds `zz-unknown = true` and `zz-other = false` leave both unknown ids and their values unchanged after every save, in the same relative order; toggling an id the registry does not know returns `UnknownFeature` and writes nothing. Add only if the existing core tests do not already assert it; the core test count must not drop. [FR-20, NFR-06, EC-22]
- [ ] `Library::save_library_state` on changed bytes — after the file is changed outside the process, the save returns `ExternalChange` and the file still holds the external bytes (same check on a read-only directory when the test user is not root; skipped, not passed, as root). [FR-21, EC-08, NFR-06]

**`tests/keyboard_smoke.py` (Python unit tests, no display)**
- [ ] `VocabularyTests` list-equality test — `test_should_list_exactly_the_actions_of_the_shortcut_table` compares `ACTIONS` with the table and would fail when `win.show-view` is added to `ACTIONS` without being in `SHORTCUTS`; the test is changed to expect `sorted(table) + EXTRA_ACTIONS` with `EXTRA_ACTIONS = ("win.show-view",)`, and a new test fails when `ACTIONS` holds a name that is neither in the table nor in `EXTRA_ACTIONS`. [FR-34, OQ-22]
- [ ] `menu_down_count` (new pure function over a `menu <action>[!],…` report line) — for the line `menu win.bold,win.italic,win.strike!,win.flush` the count for `win.flush` is 2 (a disabled item is skipped by the arrow keys); for the first item it is 0; inserting a new section before the item raises its count by the number of enabled inserted items and no literal changes; an action absent from the line raises `SmokeFailure` whose message names the action (EC-23); an action present but marked disabled raises `SmokeFailure`. [FR-34, EC-23, HD-11]
- [ ] `MENU_DOWNS` removal — the module no longer defines `MENU_DOWNS` and `menu_steps` derives each count from the last report line; a regression test builds the line for today's menu (Format 7 items, then Rename, New Chapter, Move Up, Move Down, Split Chapter, Merge With Previous Chapter, Delete Chapter, caret in last chapter so Move Down is disabled) and asserts the counts 3, 4, 5, 6, 10, 11, 12 for strike, flush, poetry, body-paragraph, split-chapter, merge-previous, delete-chapter, which are today's literals. [FR-34, FR-15]
- [ ] `every new action has a step` — a static test lists `win.preferences`, `win.show-view` and `win.rename-chapter` (via the row menu) and fails when any is not named in a `*_steps` function of the script; an action added to `ACTIONS` with no step fails (the pointer-only path of FR-34). [FR-34, NFR-01]

**Static contract tests (Python, new file `tests/test_shell_hosts.py`, no display)**
- [ ] `ProjectPage::new` size — the body of `ProjectPage::new` in `project_window.rs` has at most 60 lines (brace-counted from the signature); a fixture source with 61 lines fails; `project_window.rs` no longer defines `format_section` or `chapter_section`. [FR-01, NFR-03]
- [ ] host files are closed to modules — no file under `src/ui/hosts/` and no `hosts.rs` contains `cfg(feature = "fixture")`, the string `"fixture"`, or a literal module or view id other than the slot tables in `slots.rs`; `fixture_module.rs` is the only file that names `"fixture"` on the host side. A fixture source that breaks the rule fails. [FR-33, NFR-03]
- [ ] token discipline — no file added by this milestone (`hosts/*`, `preferences*`, `project_window/*`, `book_pane/row_menu.rs`) contains a colour literal (`#[0-9a-fA-F]{3,8}`, `rgb(`, `rgba(`) or a pixel-size literal in a CSS string outside `style.rs`; a fixture source with `#fff` fails. [NFR-07]
- [ ] no per-keystroke work — files under `src/ui/hosts/` and `preferences*` never call `connect_changed`, `connect_insert_text`, `connect_delete_range` or reach the text buffer (0 host callbacks per keystroke). [NFR-04]
- [ ] single definitions — `COMPACT_BREAKPOINT_SP` and `DESK_LABEL_MARGIN` are each defined once in `src/`; the msgids "Show or hide the Book pane" and "Show or hide the book pane" no longer both exist in `po/stesura.pot`. [FR-26, OQ-16]
- [ ] launch smoke lookup — `smoke/launch.rs` no longer defines `find_stack`, contains the name `page-stack`, and `window.rs` sets `set_widget_name("page-stack")`; the hosts name `view-host` appears once in `view_host.rs`. [FR-36, EC-24]

**`tests/test_catalogs.py` and `tests/test_documentation.py`**
- [ ] `test_catalogs` on the new code — the existing gate passes unchanged on `hosts/*`, `preferences/*`, `smoke/hosts.rs` (id constants, no user text) and `fixture_module.rs`; a Python fixture file in the style of `FixtureCase` with a hardcoded label in a `MenuEntry` literal still fails with the label named (the gate is not widened). The `.pot` template holds the msgids of "Rename", "New Chapter", "Move Up", "Move Down", "Preferences", "Optional Features" and no fuzzy entry; `po/it.po` has a non-empty msgstr different from the msgid for each of them. [FR-24, FR-25, NFR-02]
- [ ] mockup checkpoint validator (new function in `test_documentation.py`, run on `DEVELOPMENT.md` only once its 6A checkpoint heading exists) — the checkpoint lists exactly the 13 mockups (01, 02, 03, 08, 09, 12, 21, 23, 24, 25, 26, 27, 28), each with exactly one result from {matches, deviation fixed, CANON GAP with a decision, not delivered yet with a phase, not made with a reason}, and a statement of the means of capture; a fixture checkpoint with 12 rows, a row with two results, a "matches" row with no means, a "not delivered yet" row with no phase, or a "CANON GAP" row with no decision fails with the mockup number. [FR-39, FR-40]
- [ ] capture dimensions (small pure function used by the capture script or the validator) — a PNG header of 1440 × 900 is accepted for mockups 01 to 26 and 400 × 860 for 27 and 28; 1440 × 899 or the wrong pair for 27 is rejected; a missing file is reported as "not made", never as a pass. [FR-38, FR-40]

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

**Status: authored, not written, not executed** (see 7.1). "Smoke scenario" means a function of the `--smoke` binary run under `xvfb-run -a dbus-run-session` whose result is a panic on failure and one stdout line on success; "keyboard step" means a step of `tests/keyboard_smoke.py` with `xdotool` under the same display. Smoke scenarios build real hosts in a real `BookEditor` over a synthetic library (`--smoke` test library, never real data). A smoke scenario that registers test items uses plain id constants and never user text, so `tests/test_catalogs.py` passes unchanged.

**Launch smoke and the stack lookup (`smoke/launch.rs`, `window.rs`) [FR-36, EC-24]**
- [ ] `launch::run` with a second stack in the tree — a window with two views registered (`view-host` is an `AdwViewStack`) and the Go to popover opened (it holds a `gtk::Stack`): the lookup resolves the widget named `page-stack`, asserts its visible child is the project page after a book opens and the library page after Back, and the stdout is unchanged. Expected success: the Launch line of the golden.
- [ ] `launch::run` failure path — on a tree where a `gtk::Stack` exists but no widget carries the name `page-stack` (a helper builds that tree), the lookup returns `None` and the scenario panics with a message that contains `page-stack` instead of selecting the other stack; the check is run by the hosts smoke so that a regression of `find_stack` turns the run red.

**Hosts smoke (`smoke/hosts.rs`, called right after `launch::run()`) [FR-02 to FR-16, FR-32, FR-33, EC-01 to EC-06, EC-10, EC-13, EC-16, EC-17]**
- [ ] View host, one view — a book window opens with only Manuscript: `BookHosts::describe().views` is `["manuscript"]` (owner Shell, order 0), the widget tree holds an `AdwWindowTitle` with the book title in the header centre, no `AdwViewSwitcher` and no `AdwViewSwitcherBar` (walk by type name), `lookup_action("show-view")` is None, and activating the Ctrl+1 accelerator path changes nothing. At a window width below 600 sp the same holds and the subtitle shows chapter and word count.
- [ ] View host, second view — registering `test-view` (order 20, with a focusable widget) puts an `AdwViewSwitcher` with two buttons in the header centre, the `AdwWindowTitle` is not the centre child, `win.show-view` exists, `<Primary>1` and `<Primary>2` are its accelerators, and selecting each shows its page. Below 600 sp the switcher leaves the header and the revealed `AdwViewSwitcherBar` holds it; the centre shows the `AdwWindowTitle` with the corner status as subtitle (full form); growing past 600 sp restores the switcher in the centre and an empty subtitle. [EC-17]
- [ ] View host, removal — `remove_owner(Feature("t"))` while `test-view` is the visible view shows Manuscript, gives the text view the focus, keeps the caret offset, the selection bounds and the scroll adjustment value equal to their values before `test-view` was shown, removes the switcher and the bar from the tree, removes `win.show-view` and clears `<Primary>1` and `<Primary>2` (a lookup of the accelerators on the app returns none), and a second `remove_owner` returns 0. [EC-13, EC-16, FR-06]
- [ ] View host, errors — registering a second view with an id already used returns `DuplicateId` and the first page is unchanged; the Manuscript view cannot be removed by `remove_owner(Feature(..))`; activating `win.show-view` with the string `no-such` and with an integer parameter changes no view, panics nothing and logs no GLib critical. [FR-02, FR-05]
- [ ] MARGIN host — a window with no section shows the MARGIN header (heading, chapter title, word count) and the section container is not visible (`get_visible()` false, no child with a heading label, no `GtkListBox` placeholder row); registering sections `placeholders`, `cards`, `unknown-x`, `notes-link`, `darlings` in that order shows cards, placeholders, darlings, notes-link, unknown-x (OQ-11) and each heading label carries the `pane-heading` style; a duplicate id returns `DuplicateId` and shows one section; removing the owner of all sections hides the container again with no gap (container height 0). F6 with MARGIN open and no section lands on the MARGIN root (`focus margin-pane`) and never skips a region. [FR-07 to FR-10, EC-02]
- [ ] Main menu host — with no module the popover model of the button named `main-menu` lists exactly the sections `format` and `chapter` with their headings, the entries of today's menu in today's order, and no other section or separator; registering a test entry in the empty section `output` links it between chapter and app, a second in `page` links before format; removing both unlinks both sections again (model item count returns to 2). [FR-15, FR-16, EC-03]
- [ ] Row menu host — on a three-chapter book the row menu of row 2 lists the group edit (Rename) then the group order (Move Up, Move Down) with one separator between them and none at the ends (the popover tree holds one visible `GtkSeparator`); on row 1 Move Up is absent and on row 3 Move Down is absent (not insensitive); on a one-chapter book only Rename shows and the popover tree holds no visible separator; the menu holds no Page Kind…, Export Chapter… or Move to Darlings item; a test entry in the empty group `export` appears in its place and the three absent items stay absent. If the popover draws a separator for an empty section, the order group is re-registered on each sensitivity change (EC-05 fallback) and this scenario then checks that fallback. [FR-12 to FR-14, EC-05]
- [ ] Row menu targeting — with the caret in chapter 1, opening the row menu of chapter 3 by secondary click, by long press (primary button held 1.0 s with `xdotool`), by the Menu key on the focused row and by Shift+F10 on the focused row each (a) moves the caret into chapter 3, (b) selects row 3 in BOOK and shows chapter 3 in the MARGIN header, and (c) lists the same entries; a secondary click on the empty area below the last row opens no menu. [FR-13, EC-06]
- [ ] Dispatcher `BookHosts::register` — a view item to `"view"`, a MARGIN item to `"margin"`, a menu entry to `"main-menu.output"` and to `"row-menu.export"` each succeed and `describe()` lists them; `"no-such-host"`, `"main-menu.no-such"` and `"row-menu"` (no group) return `UnknownSlot`; a view item to `"row-menu.edit"` returns `WrongKind`; a duplicate id returns `DuplicateId`; after each failure `describe()` equals the report taken before the call (requires `HostsReport` to implement `PartialEq` and `Debug`, see OQ-24). `remove_owner` over all four hosts returns the sum of removed items. [FR-33, EC-10]
- [ ] Module all-or-nothing — a test `ModuleUi` whose `install` registers one valid MARGIN section and then a duplicate view id returns `Err`, leaves `describe()` equal to its state before `install` (the first contribution removed again), and `FeatureState::contribute` skips that module, logs a `g_warning` and lets the book window finish building (the scenario continues to use the window). A well-formed second module in the same `MODULES` list is still installed. [EC-10, FR-33]
- [ ] Test-only items through the five hosts — one view, one MARGIN section, one main-menu entry, one row-menu entry and one Preferences page register through their hosts from `smoke/hosts.rs` and `fixture_module.rs` with no edit of any file under `src/ui/hosts/` or `preferences.rs` (checked by `tests/test_shell_hosts.py` in 7.1 and by `git diff --stat` of the lane commit listing none of them for the test-item commit). [FR-33, FR-22]
- [ ] Per-book scope — registering `test-sec` in book A, closing A and opening book B gives a B whose `describe()` holds no `test-sec`; with the fixture module on, B holds each fixture item exactly once (no duplicate-id error from A). [FR-11, EC-14]

**Preferences and feature state (`smoke/preferences.rs`, lane B) [FR-17 to FR-23, FR-32, EC-04, EC-08, EC-09, EC-12, EC-14, EC-15, EC-20 to EC-22, NFR-05, NFR-06]**
- [ ] No module compiled (build without `fixture`) — `Preferences::has_content()` is false, `lookup_action("preferences")` on the window is None, the main-menu model holds no Preferences entry, the shortcuts dialog lists no Preferences row, and the tree dump holds no `AdwPreferencesDialog`; the scenario prints `Preferences: absent with no optional module`. The keyboard step `must_stay_quiet` presses Ctrl+, and expects no `action win.preferences` line and no error line. [FR-18, FR-32, EC-04, FR-23]
- [ ] Features page, fixture build — the page lists one `AdwSwitchRow` per descriptor the registry offers on GnomeDesktop (the `fixture` descriptor only), in one group titled "Optional Features", with the title and subtitle equal to the descriptor's translated msgids, no "All Features" row (OQ-09) and no row for ids in `library.toml` that the build does not know; the Italian run (locale smoke) shows the Italian title and subtitle. [FR-17, FR-20, EC-22]
- [ ] Toggle on and off, fixture build, no book open — turning `fixture` on writes `library.toml` with `fixture = true` (read back through the core, and the bytes of every other key unchanged), registers the fixture actions at once (`lookup_action` finds each; each registered exactly once), and opening a book then shows the fixture view, MARGIN section, main-menu entry and row-menu entry; turning it off writes `fixture = false`, removes the actions (lookup None, accelerator cleared) and, with a book open, removes the four contributions through `remove_owner`. [FR-19, EC-14, EC-21]
- [ ] Unknown ids survive — a library whose `library.toml` holds `zz-unknown = true` and `zz-other = false` is toggled 100 times through the switch row (alternating); after each save the two unknown keys have their original values; the file is parsed by the core with `InvalidRegistry` never raised. [FR-20, NFR-06, EC-22]
- [ ] Opening Preferences writes nothing — the bytes and the modification time of `library.toml` are equal before opening the dialog, after it is presented and after Esc. [NFR-06]
- [ ] Toggle save failure by external change (EC-08, EC-12) — after the app has read the state, the test writes different bytes to `library.toml` (a changed value and an extra key) and then flips the switch: the switch row returns to its stored position with the handler blocked (the handler counter reads 1, not 2), no action is registered or removed, the hosts are unchanged, an `AdwToast` is queued whose text is `error_text::message` of `ExternalChange` and holds no path, and the file still holds the external bytes. A second flip after the page is rebuilt succeeds on the refreshed state. The same flow with a second `Library` handle in the process that writes first reproduces the two-process case (EC-12): the refused toggle refreshes the switches and the actions to the disk state.
- [ ] Toggle save failure by unwritable library — the library directory is made read-only (mode 0555) and the switch flipped: same assertions as the previous scenario with the error mapped from `Io`; the scenario is reported as skipped (not passed) when the effective user is root. [FR-21, EC-08]
- [ ] Damaged `library.toml` at start (EC-09) — an invalid TOML file: the window opens with every module off, stderr holds the existing read-error message, the Preferences dialog opens, a flip fails as in the two scenarios above, and the file bytes are unchanged at the end.
- [ ] Rapid toggles (EC-15) — 20 flips of one switch in a loop on the main thread, run with `G_DEBUG=fatal-criticals` so a duplicate `add_action` aborts: after the loop the action list holds each fixture action once and the saved state equals the last position. NFR-05: the run records the time from the flip to the actions being updated for 30 flips and prints the p95 to stderr (not stdout, not the golden); the budget of 100 ms is compared in the checkpoint (see OQ-23).
- [ ] Module off while its view is shown or its popover is open (EC-13) — the fixture view is selected with a 5-character selection and a scroll offset, the main-menu popover is open on the fixture entry; switching the module off from the Preferences dialog returns to Manuscript with the caret, selection and scroll unchanged and the text view focused, and the open popover loses the entry without closing. [FR-06, FR-19]
- [ ] Close and focus (EC-20, FR-23) — Ctrl+, opens the dialog once (a second Ctrl+, opens no second dialog), Esc closes it and `focus editor` is reported (the text view, caret where it was); closing the application window while the dialog is open closes the dialog and runs the close guard of the book unchanged (a dirty book still flushes). [FR-23, EC-20]
- [ ] Page registry — a test page at order 100 and Features at 300 show in that order; `Preferences::present` twice builds the dialog afresh each time and the Features switches show the stored state after a toggle done in between; a page with a duplicate id is refused. [FR-22]
- [ ] Shortcuts dialog (FR-35) — in the fixture build with the module on, `shortcuts_dialog::build` lists Rename, Preferences and one row per view (`win.show-view`) in the layout of mockup 23, grouped by the table's `Section` values; with the module off and in the no-module build it lists none of them; no row names an action that the window does not have (the `is_present` closure is the window's `lookup_action`). [FR-35, FR-32]

**Rename, labels and short corner status (lane C) [FR-24 to FR-31, EC-07, EC-11, EC-18, EC-19]**
- [ ] Rename by keyboard (NFR-09) — focus on a BOOK row, Shift+F10, then Return (Rename is the first item) opens the `RenamePopover` for that row's chapter with the title selected: at most 2 key presses after the menu opens; typing a new title and Return writes the new title to the chapter's manifest entry (read `book.toml` back through the core) and the caret returns to the page; Esc leaves `book.toml` byte-identical; an empty title is saved as the untitled title by the existing `validate_title` rule; a title with a control character keeps the popover open with the error text and `book.toml` is unchanged (the control character is injected through the popover's entry in the smoke scenario because `xdotool` cannot type it). A pointer-free path exists for the full sequence. [FR-27, EC-07, FR-34]
- [ ] Rename on a chapter that is not the caret's — the caret is in chapter 1, the menu is opened on row 3 and Rename chosen: the popover opens for chapter 3, and after Return only chapter 3's title changed (chapters 1 and 2 byte-identical in the manifest). [FR-27, EC-06]
- [ ] Labels in English — the smoke tree dump lists the labels "Rename", "New Chapter", "Move Up", "Move Down", "Split Chapter", "Merge With Previous Chapter", "Delete Chapter" in the main menu, the row menu, the BOOK pane's add row and the shortcuts dialog, and the same strings in every place (one source). [FR-24, FR-26, FR-35]
- [ ] Labels in Italian (`locale_check.rs`, run with `LANGUAGE=it LANG=it_IT.UTF-8` and `--expect-locale it`) — each changed label and each Features-page string of the fixture descriptor resolves to its non-empty Italian msgstr, none equals the English msgid, and the Italian is in title style as OQ-04 assumes; the run fails when a msgstr is missing. [FR-25, NFR-02]
- [ ] Corner status through the layout listener — in a 1440 × 900 window with BOOK open and MARGIN closed (mockup 01 without MARGIN), `visible_status()` shows the right label without the book total and with the save state; narrowing the window (or opening a long label) until the margin is below `full + 24` switches to the short form and back to full when widened, with the left label's position unchanged (compare its allocation x before and after); a direct `set_desk_margin(full + 24)` keeps the full form and `set_desk_margin(full + 23)` gives the short form (EC-18); changing the zoom with the short form showing re-evaluates the form (EC-19); opening MARGIN moves the right label to its pane footer in the full form. [FR-28, FR-29, EC-18, EC-19]
- [ ] Corner status, compact layout — with the fixture view registered, a 400 × 860 window shows the corner status in the header subtitle in the full form and the switcher in the bottom bar; with one view the subtitle shows chapter and word count; the short form never changes the subtitle text. [FR-30, EC-17]
- [ ] Corner status and announcements — with the short form showing, a forced save failure (the existing `save_failure` scenario's injection) turns the desk label to the failed save state ("Not saved"), shows the `AdwBanner` of bible 6.8 and records exactly one polite announcement of the error; a later change of form records none; counts are not announced on a form change. Needs an observable sink for `announce` in the report mode (OQ-24). [FR-31, EC-11]

**Goldens and keyboard smoke (`tests/golden/*`, `tests/keyboard_smoke.py`) [FR-34, FR-37, EC-23, NFR-01]**
- [ ] English golden — `cargo run --locked -p stesura -- --smoke` (no `fixture`) stdout equals `tests/golden/smoke-en.txt` after the reviewed change that adds the hosts line and the `Preferences: absent with no optional module` line; before lane A's second commit and after its first commit (the pure split) it equals the old golden byte for byte. Negative: a one-line difference in the stdout (a missing hosts line) makes the CI diff fail.
- [ ] Fixture golden — the same with `--features fixture` and `tests/golden/smoke-en-fixture.txt`, holding the Features-page line. Each changed golden is diffed by hand once and the diff is quoted in the checkpoint (NFR-08). [FR-37]
- [ ] Smoke report lines — `smoke/hosts.rs` prints the registered view ids, the MARGIN section ids, the main-menu section ids and the Preferences entry in the text of the golden lines; the Italian run prints no golden but `--expect-locale it` passes. [FR-37]
- [ ] Keyboard smoke, no module — the run passes with steps for: F10 menu actions by report-derived counts, Shift+F10 row menu then Rename, Ctrl+, staying quiet, Ctrl+1 staying quiet, F6 cycle with MARGIN empty (focus never on an empty MARGIN; the region list holds corner-status, book-pane, margin-pane, header-bar as before). A deliberately pointer-only action added in a test run (a fake entry of `ACTIONS` with no key path) makes the run fail naming the action. [FR-34, FR-10, EC-23]
- [ ] Keyboard smoke, fixture — Ctrl+, opens Preferences and Esc closes it; with the fixture module on Ctrl+2 shows the fixture view, Ctrl+1 returns to Manuscript, F6 visits a focusable MARGIN section row, and the `menu` report line of the main menu lists the fixture entry with no change to any literal of the script. [FR-34, FR-05, FR-10, NFR-01]
- [ ] Accessible names — the smoke tree dump (`NFR-01`) shows a non-empty accessible name for every new control: the switcher buttons, the `AdwSwitchRow` titles, the row-menu items and the Preferences dialog's close button; a control without one fails the dump check naming the widget type. [NFR-01]

**Mockup check procedure (lane D, spec 5.4) [FR-38 to FR-40]**
- [ ] Capture run — a documented command (the smoke run under Xvfb with a capture step, or `tests/mockup_capture.py` if written) produces one PNG per delivered mockup at 1440 × 900 (400 × 860 for 27 and 28) in the mockup's state: 01 panes open (BOOK and MARGIN), 02 dimmed after 1.5 s of typing, 03 both panes closed, 08 row menu open, 09 Go to open (Ctrl+L), 12 main menu open, 21 Features page (fixture build only; otherwise recorded not made), 23 shortcuts window, 24 toast with Undo (after a move), 25 save-error banner, 26 irreversible-action alert (delete chapter), 27 narrow, 28 narrow with BOOK overlay. The capture-dimension check of 7.1 passes for all; a mockup that cannot be produced is listed as "not made" with the reason (OQ-15: real GNOME is not made unless the owner runs it). [FR-38, FR-40]
- [ ] Recorded result — the 6A checkpoint of `DEVELOPMENT.md` holds 13 rows and passes the validator of 7.1; mockup 01 records "not delivered yet" for the Notes tab, the MARGIN sections and "today" count with their phases (7, 7, 14); 08 records Rename, Move Up and Move Down as matching and Page Kind…, Export Chapter… and Move to Darlings as not delivered yet (13, 15, 7); 12 and 21 record the deviations of OQ-09, OQ-10 and OQ-18; a pixel or sample-text difference appears nowhere as a deviation. [FR-39, FR-40]

**Quality gates (AGENTS section 5) and NFR coverage [NFR-02, NFR-03, NFR-04, NFR-06, NFR-08]**
- [ ] Gates on the exact candidate SHA — `cargo test --locked -p stesura-core` (count not lower than the base commit), `cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, the English, fixture, Italian and keyboard smokes, `python3 tests/test_catalogs.py`, `test_packaging.py`, `test_flatpak.py` (finish-args unchanged: no new permission), `test_features.py`, and the new `tests/test_shell_hosts.py` are all green in CI on the candidate SHA; a gate that did not run is recorded as not run. [NFR-08]
- [ ] NFR-03 complexity — the aggregate cyclomatic complexity of each new or edited file under `src/ui/` is below 500 when a tool is available, else the checkpoint states that it is unmeasured (no claim without evidence). [NFR-03]
- [ ] NFR-04 window construction — the time to build a book window with 20 registered test entries (views excluded) against none, 30 builds each, p95 difference printed to stderr by the hosts smoke and recorded; the 50 ms threshold is checked in the checkpoint, not gated in CI (OQ-23). [NFR-04]

### 7.3 Acceptance tests

<!-- OWNER: sp-pm (initial draft), sp-qa (enrichment).
     Map each FR to at least one acceptance test.
     "Existing tests affected" lists tests that must break or be updated
     because the FR changes existing behaviour. Leave blank for net-new behaviour. -->

The UI canon `docs/canon/ui-design-bible.md` is present. It asserts the full four-view layout, while this milestone shows one view: rows below assert the "One view only" rule of §6.1 and record a CANON GAP (OQ-08) instead of the four-view switcher.

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | The base build and the smoke golden `tests/golden/smoke-en.txt`. | Only the constructor split is applied. | `ProjectPage::new` calls separate main-menu, corner-status and host modules and the smoke output equals the golden, byte for byte. | project_window unit tests keep passing |
| FR-01 | The split build. | Lanes A and C each add a change to the host and the alignment modules. | Neither change edits the other lane's module file; `project_window.rs` takes no new field per host. |  |
| FR-02 | A test-only view `test-view` with order 20. | It registers through the view host. | The stack holds Manuscript and `test-view` in order, and selecting each shows its page. |  |
| FR-02 | A registration with an id already used. | It registers. | The host rejects it with a reported error and the first page is unchanged. |  |
| FR-03 | Only Manuscript registered, window 1440 × 900. | The project window opens. | The header centre holds `AdwWindowTitle` with the book title per bible §6.1 One view only; no `AdwViewSwitcher` or `AdwViewSwitcherBar` is in the widget tree. | `src/ui/smoke/launch.rs` stack checks |
| FR-03 | Only Manuscript registered, window below `breakpoint.compact`. | The window narrows. | No `AdwViewSwitcherBar` exists and the header subtitle shows chapter and word count per bible §6.1. |  |
| FR-04 | `test-view` registered, 1440 × 900. | The window opens. | The header centre holds `AdwViewSwitcher` with Manuscript and `test-view`, and the title is not shown there per bible §6.1 Centre. |  |
| FR-04 | `test-view` registered, window below `breakpoint.compact`. | The window narrows. | The switcher is in an `AdwViewSwitcherBar` at the bottom and not in the header centre; going back to 1440 px restores the header switcher. |  |
| FR-04 | `test-view` registered, then its registration removed. | The book window closes and a new one opens. | The new window has one view and no switcher. |  |
| FR-05 | `test-view` registered. | The keys that select a view are pressed. | The view changes and the shortcuts window lists the action; with no second view the key does nothing and no action is listed. |  |
| FR-06 | A caret, a selection and a scroll offset in Manuscript, `test-view` registered. | The user selects `test-view` and then Manuscript. | Caret, selection and scroll equal their values before leaving (NAT-04). |  |
| FR-07 | A test-only section `test-sec` with order 10. | It registers through the MARGIN host. | MARGIN shows the chapter title and word count header and then `test-sec`, styled with `type.pane-heading` per bible §6.3. |  |
| FR-07 | The same section is registered twice. | The second registration is made. | The host reports an error and shows one section. |  |
| FR-08 | Test sections ranked as Placeholders, Cards and notes link, registered in that order. | MARGIN renders. | The order is Cards, Placeholders, Darlings from this chapter and the chapter notes page link per bible §6.3, whatever the registration order. |  |
| FR-08 | A section with a rank unknown to the bible order. | It registers. | It is placed after the last known section and the order of the others is unchanged [ASSUMED]. |  |
| FR-09 | No section registered, MARGIN open at 1440 × 900. | The window opens. | MARGIN shows the chapter title and word count only, with no heading, no empty list and no disabled row per bible §6.3 and UX-14. |  |
| FR-09 | A section registered and then removed. | MARGIN renders. | The section's heading and rows are gone and no gap remains. |  |
| FR-10 | `test-sec` registered with a focusable row. | F6 is pressed repeatedly from the page. | Focus visits corner status, BOOK, MARGIN and header bar in the order of bible §6.1, and Shift+F6 reverses it. | keyboard smoke F6 cycle |
| FR-10 | No section registered. | F6 is pressed repeatedly. | Focus never lands on an empty MARGIN and the cycle keeps its other regions. | keyboard smoke F6 cycle |
| FR-11 | `test-sec` registered for book A. | Book A closes and book B opens. | Book B's MARGIN has no `test-sec`. |  |
| FR-12 | Test entries in two groups at orders 10 and 20. | The row menu opens. | Entries appear in group order with one separator between the groups and none at the ends per mockup 08. |  |
| FR-12 | A group with no entries. | The row menu opens. | No separator or blank space stands for it. |  |
| FR-13 | A book with three chapters, 1440 × 900. | The menu opens by secondary click and again by Shift+F10 on a focused row. | Both show the group Rename, then the group Move Up and Move Down, per mockup 08 and bible §6.3 Row menu. |  |
| FR-13 | The first chapter row. | The menu opens. | Move Up is absent for the first row and Move Down for the last, never disabled [ASSUMED]. | book_pane tests |
| FR-14 | A build with no optional module. | The row menu opens. | No Page Kind…, Export Chapter… or Move to Darlings item exists, enabled or disabled (spec §5.3). |  |
| FR-14 | `test-entry` registered in a third group. | The row menu opens. | `test-entry` appears and the three absent items are still absent. |  |
| FR-15 | Format and Chapter sections only. | The main menu opens. | Both sections show in their old order, built through the section host, with the groups of mockup 12 as far as their features exist. |  |
| FR-15 | A test section registered with order between them. | The menu opens. | It appears between them, separated by one separator on each side. |  |
| FR-16 | No optional module. | The main menu opens. | It lists no Snapshots, Export, Focus Mode, Typewriter Scrolling or Page entries and no empty section per bible §6.1 and mockup 12. |  |
| FR-16 | A test section that registers no entry. | The main menu opens. | No separator or heading is drawn for it. |  |
| FR-17 | The `fixture` feature registered with label and description. | Preferences opens. | A Features page lists one `AdwSwitchRow` titled with the translated label and subtitled with the translated description per bible §6.9 and mockup 21. |  |
| FR-17 | A registry with two modules. | Preferences opens in Italian. | Each row's title and subtitle come from `po/it.po` and none is shown in English. |  |
| FR-18 | No module compiled in the build. | The main menu opens and `win.preferences` is looked up. | No Preferences item and no such action exist, per bible §6.9 and spec §5.3. |  |
| FR-18 | The `fixture` build. | The main menu opens. | A Preferences item exists and activates the window. |  |
| FR-19 | A module off. | Its switch row is turned on. | Its actions and menu entries exist at once and `library.toml` records it on. |  |
| FR-19 | The module on. | Its switch row is turned off and the library reopens. | Its actions and menu entries are gone (absent, not insensitive) and the file records it off. |  |
| FR-20 | `library.toml` with an unknown feature id on. | A known module is toggled twice. | The unknown id and its value are unchanged in the file. |  |
| FR-20 | A read-only `library.toml`. | A module is toggled. | No unknown id is lost or altered. |  |
| FR-21 | A library path that rejects writes. | A switch is turned on. | The switch returns to off, an error message is shown and the actions are not registered. |  |
| FR-22 | A test-only page `test-page`. | It registers and Preferences opens. | The window shows Features and `test-page` and the `AdwPreferencesDialog` source file is unchanged. |  |
| FR-23 | The project window with focus on the page and a module present. | Ctrl+, is pressed. | Preferences opens; Esc closes it and the caret is where it was. | keyboard smoke |
| FR-23 | No module compiled. | Ctrl+, is pressed. | Nothing opens and no error is shown. |  |
| FR-24 | The English build. | The window, the row menu and the main menu are read in the smoke tree. | Labels read New Chapter, Move Up and Move Down, and every label of the shell is in header capitalisation per bible §6.3. | golden smoke strings |
| FR-24 | Any label of the shell. | `tests/test_catalogs.py` runs. | It reports no hardcoded user string and no mismatch between the shortcut table and the menus. |  |
| FR-25 | The Italian locale. | The Italian smoke runs with `--expect-locale it`. | Every changed label is the Italian msgstr, in Italian title style, and none is English. | Italian smoke |
| FR-25 | `po/it.po`. | The catalogs are regenerated. | No changed msgid lacks a translation and no fuzzy entry remains. |  |
| FR-26 | The accelerator table. | The shortcuts window and the menus are read. | The same text appears in all three for Move Up, Move Down, New Chapter and Rename. |  |
| FR-27 | A chapter row in the BOOK pane. | The user opens the row menu and activates Rename. | The row enters edit mode with its title selected; Enter commits the new title, per bible §6.3 and mockup 08. |  |
| FR-27 | The same row in edit mode. | Esc is pressed, or an empty title is committed. | The old title stays and the library is unchanged on disk. |  |
| FR-28 | Window 1440 px, BOOK open, MARGIN closed. | The corner status renders. | The right label omits the book total and keeps the save state per bible §6.2 and mockup 01; the left label is unchanged. | corner_status tests |
| FR-28 | A desk margin wider than the right label. | The corner status renders. | The full form shows. | corner_status tests |
| FR-29 | The short form showing. | The BOOK pane closes. | The full form shows and nothing overlaps the sheet. |  |
| FR-29 | The full form showing. | The window narrows until the margin is too small. | The short form shows with no jump of the left label. |  |
| FR-30 | `test-view` registered, window below `breakpoint.compact`. | The window narrows. | The corner status is in the header subtitle, the switcher is in the bottom bar and the subtitle is not hidden. |  |
| FR-30 | One view and the compact layout. | The window narrows. | The subtitle shows chapter and word count and the short form logic does not alter it. | corner_status tests |
| FR-31 | The short form showing. | A save error occurs. | The live region announces it at once and the banner of bible §6.8 is not replaced. |  |
| FR-32 | A build without `fixture`. | The smoke run dumps the widget tree. | It holds no switcher, no MARGIN section, no extra main-menu entry, no extra row-menu entry and no Preferences entry. |  |
| FR-32 | A build with `fixture`. | The same dump. | Only the fixture's own entries appear and nothing for a feature that is not compiled. |  |
| FR-33 | Test-only items for all five hosts. | They register in a test. | Each appears in its host and `git diff --stat` shows no host file changed by the test. |  |
| FR-33 | A registration at an unknown host id. | It registers. | The error is reported and no host changes. |  |
| FR-34 | The built window. | `tests/keyboard_smoke.py` runs. | It has steps for the row menu by Shift+F10, Rename, Preferences by Ctrl+, and a test view, and all pass. | keyboard smoke |
| FR-34 | A pointer-only path is listed for an action. | The smoke runs. | The run fails. |  |
| FR-35 | The `fixture` build. | The shortcuts window opens. | It lists Rename and Preferences and any view action, in the layout of mockup 23. |  |
| FR-35 | A build with no module. | The shortcuts window opens. | It lists no action for a module that does not exist. |  |
| FR-36 | A second `GtkStack` (the view host) in the tree. | The launch smoke runs. | It selects the Manuscript content stack by its name and fails if that name is absent. | `src/ui/smoke/launch.rs` |
| FR-36 | The Manuscript stack renamed. | The smoke runs. | It fails instead of passing on another stack. |  |
| FR-37 | The English, fixture and Italian smoke runs. | They run. | Each output equals its golden after a reviewed change that lists the new host lines. | `smoke-en.txt`, `smoke-en-fixture.txt`, Italian smoke |
| FR-38 | The candidate build and a display under Xvfb or real GNOME. | Mockups 01, 02, 03, 08, 09, 12, 21, 23 to 28 are captured. | One capture exists per mockup at 1440 × 900 (400 × 860 for 27 and 28) in the mockup's state, and the means is stated. |  |
| FR-38 | A mockup that cannot be reproduced in the means used. | The check is made. | It is recorded as not made with its reason. |  |
| FR-39 | The `DEVELOPMENT.md` checkpoint. | It is read. | It lists 13 mockups, each with one of the four results, the means of capture and the screens' composition points of spec §5.4 point 1. |  |
| FR-39 | A mockup of a later element, such as the Notes tab in 01. | The result is recorded. | It reads not delivered yet with the delivering phase. |  |
| FR-40 | A deviation of composition. | The check finds it. | It is fixed in this milestone or logged as a `CANON GAP` with an owner decision. |  |
| FR-40 | A pixel-level or sample-text difference. | The check finds it. | It is not counted as a deviation (spec §5.4 point 1). |  |
| FR-01 | Lane A's first commit (pure move) is built. | `cargo test --locked --workspace` and the English and fixture smokes run. | Test counts are not lower than at the base commit, both smoke outputs equal their goldens byte for byte, and `ProjectPage::new` is at most 60 lines (NFR-03). | project_window unit tests |
| FR-02 | Manuscript only, then `test-view` (order 20) and a second `test-view-b` with the same order 20. | The hosts report is read. | Manuscript comes first (id `manuscript`, owner Shell, order 0), then the two test views in registration order; the stack is the `AdwViewStack` named `view-host`. |  |
| FR-03 | Only Manuscript registered. | The widget tree of the window is dumped. | It holds no `AdwViewSwitcher`, no `AdwViewSwitcherBar`, and `win.show-view` does not exist (EC-01). | smoke tree dump |
| FR-05 | `test-view` registered (two views), 1440 × 900. | Ctrl+2 then Ctrl+1 are pressed. | `win.show-view` shows the second then the first view and focus goes to the shown view's focus target; Ctrl+1 to Ctrl+2 are the accelerators of bible §6.1 "Ctrl+1…4", by position. | keyboard smoke `ACTIONS` |
| FR-05 | Two views, then the second removed. | Ctrl+2 is pressed. | Nothing happens and nothing is reported; the action and the accelerator are gone (HD-13). |  |
| FR-05 | Two views. | `win.show-view` is activated with the id `no-such` or with a non-string parameter. | The visible view is unchanged, no panic and no GLib critical occur. |  |
| FR-06 | Two views; a 5-character selection and a non-zero scroll offset in Manuscript; `test-view` shown. | The module that owns `test-view` is switched off from Preferences. | Manuscript is shown, the text view has focus, and caret, selection and scroll equal their values before leaving (EC-13, NAT-04). |  |
| FR-06 | Manuscript shown with two views. | The user selects `test-view` and Manuscript three times. | The text view and its scroller are the same widgets each time (never rebuilt) (EC-16). |  |
| FR-07 | `test-sec` registered. | MARGIN renders. | The section heading is `type.pane-heading` (12 px start padding, 18 px top) and sits below the chapter title and word count header per bible §6.3 Side panes. |  |
| FR-11 | Items registered by Shell and by the owner `fixture`. | The fixture module is switched off, twice. | Only the fixture items are removed, the Shell items stay (Manuscript, Format, Chapter, Move Up, Move Down), and the second removal changes nothing. |  |
| FR-11 | Book A open with the fixture module on. | Book A closes and book B opens. | B holds each fixture item once and no duplicate-id error is logged. |  |
| FR-12 | A chapter row of the BOOK pane. | The row menu opens. | It renders per bible §6.3 Row menu and mockup 08 as sections of a `GtkPopoverMenu` in the order edit, order, with header-capitalised labels and no icons the mockup lacks. |  |
| FR-13 | The caret in chapter 1, a three-chapter book. | The menu is opened on row 3 by secondary click, by long press (held 1 s), by the Menu key and by Shift+F10. | Each opens the same entries, after the caret moved to chapter 3 and MARGIN follows (EC-06, bible §6.1 panes mirror the caret). |  |
| FR-13 | A one-chapter book. | The row menu opens. | Only Rename shows, with no separator and no empty group (EC-05). |  |
| FR-13 | The BOOK pane, below the last row. | A secondary click is made on the empty area. | No menu opens. |  |
| FR-15 | Format and Chapter registered. | The main menu opens. | The sections carry the headings "Format" and "Chapter" and the entries and order of the build before 6A (keyboard smoke counts are unchanged). | keyboard smoke `MENU_DOWNS` |
| FR-17 | The `fixture` descriptor, Preferences open in English. | The Features page is read. | One group "Optional Features" holds one `AdwSwitchRow` per compiled module, each with its one-line subtitle, no "All Features" row and no row for an unknown id (CANON GAP OQ-09, mockup 21, bible §6.9 `AdwPreferencesDialog` with page Features). |  |
| FR-19 | No book open, the module off. | Its switch is turned on, then a book is opened. | The fixture actions exist, and the book shows the fixture view, section and entries (EC-14). |  |
| FR-19 | The module on. | Its switch is flipped 20 times in a row. | Each action is registered once, no GLib critical occurs, and the stored state equals the last switch position (EC-15). |  |
| FR-21 | `library.toml` changed outside Stesura after it was read. | A switch is flipped. | The switch returns to its stored position and the toggle does not run twice; a toast shows the error text without a path; the actions and hosts are unchanged and the external bytes stay (EC-08, EC-12). |  |
| FR-21 | `library.toml` is damaged at start. | The window opens, Preferences opens and a switch is flipped. | All modules start off, stderr holds the read-error message, the flip fails as above and the file is unchanged (EC-09). |  |
| FR-21 | A save error on a toggle. | The error is shown. | It is an `AdwToast` as architect EC-08 says; bible §6.8 maps "Save or I/O error" to `AdwBanner`, so this row records a CANON GAP to be decided (OQ-20). <!-- CANON GAP: toggle failure feedback, toast (EC-08) vs banner (§6.8) --> |  |
| FR-22 | `test-page` at order 100 and the Features page. | Preferences opens twice with a toggle between. | `test-page` precedes Features, the dialog is built afresh and Features shows the stored state; a page with a duplicate id is refused. |  |
| FR-23 | Preferences open from a project window with a selection in the page. | Ctrl+, is pressed again, then Esc. | No second dialog opens; Esc closes it and the caret and selection are those before opening (bible §6.1 "Esc returns the caret", HD-14). | keyboard smoke |
| FR-23 | The library (bookshelf) page shown. | Ctrl+, is pressed. | Behaviour is as decided in OQ-21; until decided, the test asserts only the project window case. |  |
| FR-24 | `tests/test_catalogs.py` and the accelerator unit tests. | A label such as "New chapter" or "Move up" is put in a fixture table. | The capitalisation test fails naming the label; the shipped labels pass; tooltips are exempt. |  |
| FR-25 | `po/it.po` and the Italian smoke. | Any changed label has no Italian msgstr or is fuzzy. | The catalog gate and the Italian smoke fail and name the msgid. | Italian smoke |
| FR-26 | One label changed in the shortcut table (unit fixture). | The menu entry, the row menu entry and the shortcuts-dialog row are read. | All three show the changed text; no host call site holds a literal for a table action. |  |
| FR-27 | The caret in chapter 1, row 3 chosen. | Rename is chosen from the row menu (aligned with HD-07: the existing `RenamePopover`, not an inline row editor; OQ-19). | The popover opens for chapter 3 with the title selected, Enter commits only chapter 3, Esc or no change leaves the library bytes identical, a control character keeps the popover open with the error text. <!-- CANON GAP: FR-27 row 1 says "row enters edit mode"; HD-07 decides the popover; owner confirms at the check of mockup 08 --> |  |
| FR-27 | The row menu just opened by Shift+F10. | Return is pressed. | Rename starts with 1 key press after the menu opened (NFR-09). | keyboard smoke |
| FR-28 | Window 1440 × 900, BOOK open, MARGIN closed; a book total in the right label. | The desk margin is exactly `full + 24` px, then `full + 23` px. | Full form at `full + 24` (strict comparison), short form at `full + 23`, the left label unchanged (EC-18, bible §6.2). | corner_status tests |
| FR-28 | The short form showing. | Each of the three save states shows (saved, saving, failed). | The right label is the save state alone and carries no digit; it uses `page.ink-muted` on the desk per bible §6.2. |  |
| FR-29 | The short form showing and the zoom is changed. | The layout listener runs. | The form is re-evaluated with no jump of the left label (EC-19); opening MARGIN puts the full right label in the pane footer above its 1 px separator per bible §6.2. |  |
| FR-30 | `test-view` registered, window 400 × 860. | The window is read. | The header centre shows the `AdwWindowTitle` with the full corner status as subtitle and the `AdwViewSwitcherBar` is revealed per bible §6.1 and §6.2 "Below `breakpoint.compact` both move into the header subtitle"; widening past 600 sp restores the centre switcher and an empty subtitle (EC-17). |  |
| FR-31 | The short form showing. | A save error occurs, then the window width changes. | Exactly one polite announcement of the error is recorded, the `AdwBanner` of bible §6.8 shows, and the form change announces nothing (EC-11). |  |
| FR-33 | A test module whose second registration is a duplicate id. | The module installs. | Its first contribution is removed again, a warning is logged, the book opens and another module still installs (EC-10). |  |
| FR-35 | The `fixture` build, module on, shortcuts window opened with Ctrl+?. | The dialog is read. | It is an `AdwShortcutsDialog` that lists Rename, Preferences and one row per view in the layout of mockup 23 and bible §6.1; no row stands for an action the window lacks. |  |
| FR-36 | The Go to popover open and two views registered. | The launch smoke selects the page stack. | It finds the widget named `page-stack` and checks its visible child; the other stacks are ignored. | `src/ui/smoke/launch.rs` |
| FR-37 | A golden file with one line missing. | CI diffs the smoke stdout against it. | The diff fails and names the line; the Italian run has no golden and is judged by `--expect-locale it`. | golden diff |
| FR-38 | A capture of mockup 27 at 1440 × 900. | The capture check runs. | It is rejected (400 × 860 is the mockup size); a missing capture is listed as "not made" with a reason and is never counted as a match. |  |
| FR-39 | A checkpoint with a row "matches" and no means of capture. | The validator runs. | It fails naming the mockup number. | `tests/test_documentation.py` |

The rows after the FR-40 row (the 41 rows that start with FR-01 "Lane A's first commit" and end with FR-39) were added by sp-qa (enrichment only: negative and edge rows, canon-compliance rows, and the FR-27 row aligned with HD-07). No row written by sp-pm was changed or removed. Canon file present: no canon-absent notice and no `[CANON-DEFERRED]`.

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

Assessment: `docs/specs/sp-20261224-m6a-shell-hosts-mockup-alignment-assessment/consolidated-inputs.md` (verdict APPROVE WITH NOTES, on the condition that lane A lands the host seams and the `ProjectPage::new` split before lane C edits a shared file).

- [ ] **OQ-01** — [ASSUMED] Lane order: A, then C on `project_window.rs` and `book_pane.rs`; B beside A, adding Preferences to the main menu only after the menu host exists (FR-15, FR-18).
- [ ] **OQ-02** — [ASSUMED] The core stays GTK-free and names a host slot only by a string id; no change to the `FeatureDescriptor` beyond what registration needs. If a surface hint in core is wanted, the architect decides it.
- [ ] **OQ-03** — [ASSUMED] Rename reuses the existing rename mechanism of the BOOK pane (F2 as in mockup 08); if none exists, the architect adds the smallest one (FR-27).
- [ ] **OQ-04** — [ASSUMED] Italian "header capitalisation" means Italian title style (initial capital on the first word and proper nouns), not English title case (FR-25).
- [ ] **OQ-05** — [ASSUMED] The short corner status drops the book total only. Because the "today" count arrives in M14, today's short form is the save state alone; the left label is unchanged (FR-28).
- [ ] **OQ-06** — [ASSUMED] Move Up is absent on the first row and Move Down on the last, as NAT-07 forbids items that do not apply; the mockup shows both on a middle row (FR-13).
- [ ] **OQ-07** — [ASSUMED] Ctrl+, opens Preferences (shown in mockup 12) and is clash-free in the shortcut table; the Preferences item is absent, not disabled, while no page has content (FR-23, FR-18).
- [ ] **OQ-08** — [ASSUMED] CANON GAP: the bible's header centre shows four views; with one view the build shows the book title, as §6.1 "One view only" says. The registered-but-hidden switcher appears with the second view, visible from M7 (FR-03, FR-04).
- [ ] **OQ-09** — [ASSUMED] CANON GAP: mockup 21 shows groups (Planning, Writing), an "All Features" row and 15 rows. Until M14 the Features page shows one row per existing module in a single group, with no "All Features" row, since that row would act on modules that do not exist (FR-17).
- [ ] **OQ-10** — [ASSUMED] Mockup 12 shows Page, Focus Mode, Snapshots and Export groups; only the entries whose feature exists appear in 6A. The existing Format and Chapter sections stay where they are, and the mockup-12 group order governs where later sections rank (FR-15, FR-16).
- [ ] **OQ-11** — [ASSUMED] A MARGIN section of unknown rank is placed last; the host's rank list holds the four bible sections (FR-08).
- [ ] **OQ-12** — [ASSUMED] The thresholds of NFR-03, NFR-04, NFR-05 and NFR-09 (60 lines, 50 ms, 100 ms, 2 key presses) are first values to be confirmed at the architect read.
- [ ] **OQ-13** — [ASSUMED] The test-only view, section, entries and module are compiled only with the `fixture` feature and never in a shipped build; untranslated fixture msgids stay out of any shipped path (FR-33).
- [ ] **OQ-14** — [ASSUMED] Registrations belong to the book window (`ProjectPage` is built per `BookEditor`) and are documented as such; a global registry is not introduced (FR-11).
- [ ] **OQ-15** — [ASSUMED] The means of the mockup check is the smoke run under Xvfb, with real GNOME recorded as not made unless the owner does it (FR-38, FR-39).
- [ ] **OQ-16** — Assessment issues kept as design notes for the architect, not FRs: I-5 (header centre is a `WindowTitle`; covered by FR-30), I-6 (inline row menu; covered by FR-12), I-7 (duplicated width constant; FR-28 should read one constant), I-8 (stale comment in `corner_status.rs`), the repeated pane setters in the compact breakpoint (only the last matching breakpoint applies, so a new setter must repeat them), the `FeatureAction` central switch in `feature_actions.rs`, the three vacuous `feature_actions` tests without `fixture`, and the unmeasured complexity of `chapter_actions.rs` and `navigation_actions.rs`.
- [ ] **OQ-17** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Notes, Outline and Darlings views and the visible switcher (M7, M8); MARGIN sections Placeholders, Darlings and notes link (M7), Cards (M14); Move to Darlings (M7); Page Kind… and the split button (M13); Export Chapter… (M15); "today" count and the 15-row Features list (M14); General, Page and Shortcuts pages of Preferences (M13).
- [ ] **OQ-18** — [ASSUMED] Mockup 12 also shows Keyboard Shortcuts and About Stesura; if the build lacks either, they are left to the milestone that owns them and recorded as a deviation in the check (FR-39).
- [ ] **OQ-19** — [sp-qa] FR-27 wording conflict. The §7.3 row of FR-27 written by sp-pm says "the row enters edit mode", while HD-07 decides that Rename opens the existing `RenamePopover` on the page. The rows added by sp-qa follow HD-07; the older row stays and is read as "the rename editor opens for that row's chapter". If the owner prefers an inline row editor at the check of mockup 08, the Rename rows of 7.2 and 7.3 are rewritten. Not testability-blocking.
- [ ] **OQ-20** — [sp-qa] [OQ-CANON-GAP] Feedback for a toggle that cannot be saved. EC-08 uses an `AdwToast` inside the Preferences dialog; bible §6.8 maps "Save or I/O error" to an `AdwBanner` at the top of the content area (the banner belongs to the book window, not the dialog). The tests assert the toast of EC-08; the owner or architect confirms or records a bible decision. Not blocking.
- [ ] **OQ-21** — [sp-qa] Scope of Ctrl+,. FR-23 says "from the project window"; the architect installs `win.preferences` at the `Workspace` (window) level, so it may also fire on the library (bookshelf) page, where no main-menu entry exists. The tests cover the project window only; the library-page behaviour needs a decision (open, or inert). Not blocking.
- [ ] **OQ-22** — [sp-qa] `tests/keyboard_smoke.py` `VocabularyTests.test_should_list_exactly_the_actions_of_the_shortcut_table` requires `ACTIONS` to equal the actions of `SHORTCUTS`, while HD-11 adds `win.show-view` to `ACTIONS` and it is not a table entry. The test is changed as 7.1 describes (an explicit `EXTRA_ACTIONS` set); lane B must make that change in the same commit as the `ACTIONS` edit, or the Python unit run goes red.
- [ ] **OQ-23** — [sp-qa] [ASSUMED] NFR-04 (50 ms) and NFR-05 (100 ms) are p95 budgets that are noisy under Xvfb in CI. They are measured and printed to stderr by the smoke, recorded in the checkpoint and not gated; the owner confirms that a recorded measurement is enough, or sets a gate with a margin.
- [ ] **OQ-24** — [sp-qa] Testability hooks the architect must keep or add (blocking for FR-31 and the dispatcher scenarios if absent): (a) `HostsReport` derives `PartialEq` and `Debug` (unchanged-after-error assertions); (b) the keyboard report mode has an observable sink for `announce` (for example a line `announce <text>`) so "one announcement at once" can be asserted; (c) the `menu` report line covers the row menu as well as the main menu; (d) the smoke tree dump exposes accessible names (NFR-01); (e) the smoke has a way to count handler invocations of a switch row (EC-08 "does not toggle twice").
- [ ] **OQ-25** — [sp-qa] [ASSUMED] FR-05 and HD-13 install `<Primary>1` to `<Primary>9` by position, while bible §6.1 names "Ctrl+1…4". The tests assert positions 1 and 2 (the only ones that can exist before M7) and that no accelerator exists beyond the registered count; confirm that nine is intended.
- [ ] **OQ-26** — [sp-qa] Complexity (NFR-03, AGENTS 2.6) has no measuring tool in the repository, so the 500-per-file limit is disclosed as unmeasured in the checkpoint unless a tool is added; the tests cover the 60-line limit of `ProjectPage::new` only.
- [ ] **OQ-27** — [sp-qa] Coverage note: no test executes a real GNOME, Wayland or Orca session; the mockup check, focus return and accessible names are verified under Xvfb only and recorded as such (AGENTS section 5). Mockup 21 can be captured only in a `fixture` build, so its capture is a development build, not the shipped one.

## 9. Glossary

**Conditional** — omit this section if `parent_spec` is set and its §9 covers every domain term used in this spec.

<!-- If a parent_spec exists, inherit its glossary (spec §9).
     Only add terms here that are new to THIS spec or that refine
     a parent definition for this specific context.
     Do not redefine terms from the parent — reference them. -->


| Term | Definition |
|------|------------|
| | |
