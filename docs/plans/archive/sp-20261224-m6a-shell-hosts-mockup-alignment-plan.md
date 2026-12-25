> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] Milestone 6A: Shell hosts and mockup alignment

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 6A
```

**Date**: 2026-12-24
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-24
**Spec ref**: `docs/specs/sp-20261224-m6a-shell-hosts-mockup-alignment-spec.md`

---

## 1. Context

This plan implements Milestone 6A of the 1.0 long plan (gap map G-01 to G-08; parent FR-36, FR-37, FR-38, FR-30): the project window gets registrable hosts for views, MARGIN sections, chapter-row-menu groups, main-menu sections and Preferences pages, a Features page built from the feature registry, header-capitalised labels with Rename in the row menu, a short corner status, and the first recorded mockup check. It follows spec §4.5 (lanes A hosts, B Preferences, C alignment, D check): A first, B beside A and wiring into the window only after A, C after A, D last, and `ProjectPage::new` is split before any host is added (TASK-01). The code assessment (`docs/specs/sp-20261224-m6a-shell-hosts-mockup-alignment-assessment/consolidated-inputs.md`) fixes the Wave 1 debt: the monolithic constructor, and the launch smoke's first-stack lookup (replaced by a name lookup in TASK-10 before any second stack can exist in a shipped path). Environment: all tasks are pure TDD by one agent; GTK smokes run as `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (add `--features fixture` for the fixture run, `LANGUAGE=it LANG=it_IT.UTF-8 ... --expect-locale it` for Italian); the keyboard smoke is `xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py`; the Flatpak cannot be built on this host and is tested only through the CI workflow with the owner's authorization. UI canon `docs/canon/ui-design-bible.md` is present. Spec §6.2 (Spec Impact) and §6.3 (Help Impact) are absent, so no help-update wave is generated.

⚠️ **Spec gaps and decisions taken by this plan** (none blocks decomposition; all are mirrored in section 6):
- **F6 and MARGIN (FR-10)**: spec 7.1/7.2 say F6 lands on the MARGIN root with no section and the region list is unchanged, while 7.3 FR-10 says focus never lands on an empty MARGIN. [ASSUMED] The conservative reading: the MARGIN root stays an F6 region whenever the pane is open (as today); sections are reached with Tab. TASK-12 implements and tests it; the owner may reverse it.
- **FR-27**: the row said "the row enters edit mode"; spec HD-07 decides the existing `RenamePopover` (CANON GAP, owner confirms at mockup 08). This plan follows HD-07 (TASK-21).
- **Testability hooks (OQ-24)** are made explicit tasks' work: `HostsReport: PartialEq + Debug` (TASK-09), the `announce` sink (TASK-19), the handler counter (TASK-17), the accessible-name tree dump (TASK-22), the row-menu `menu` report line (TASK-13).
- **NFR-03 complexity** has no measuring tool (OQ-26): disclosed as unmeasured in TASK-25 unless a tool is added. NFR-04/NFR-05 are measured and recorded, not gated (OQ-23).
- **NFR-09** is referenced by the spec's rename-key-press budget (at most 2 presses after the menu opens); its table row was not in the part read by the planner beyond that budget, so TASK-22 asserts the budget stated in 7.2.
- Open questions OQ-20 (toast vs banner), OQ-21 (Ctrl+, on the library page), OQ-25 (nine accelerators) are not blocking: tests cover the project window only and the toast, as spec 7 states.

---

## 2. Dependency Graph

```mermaid
graph TD
    T01["TASK-01 split ProjectPage::new"]
    T02["TASK-02 host core + slots"]
    T03["TASK-03 FeatureActions unregister"]
    T04["TASK-04 shortcuts dialog filter"]
    T05["TASK-05 MenuHost"]
    T06["TASK-06 ViewHost"]
    T07["TASK-07 MarginHost"]
    T08["TASK-08 Preferences registry"]
    T09["TASK-09 BookHosts dispatcher"]
    T10["TASK-10 ProjectPage wiring"]
    T11["TASK-11 row menu host"]
    T12["TASK-12 BookPage/Shell join"]
    T13["TASK-13 keyboard menu report"]
    T14["TASK-14 FeatureState"]
    T15["TASK-15 hosts smoke + goldens"]
    T16["TASK-16 fixture module"]
    T17["TASK-17 Features page"]
    T18["TASK-18 Workspace wiring"]
    T19["TASK-19 short corner status"]
    T20["TASK-20 contribute hook"]
    T21["TASK-21 labels + Rename"]
    T22["TASK-22 keyboard steps"]
    T23["TASK-23 Italian catalog"]
    T24["TASK-24 Preferences robustness"]
    T25["TASK-25 mockup check"]
    T02 --> T05
    T02 --> T06
    T02 --> T07
    T02 --> T08
    T05 --> T09
    T06 --> T09
    T07 --> T09
    T01 --> T10
    T05 --> T10
    T06 --> T10
    T05 --> T11
    T09 --> T12
    T10 --> T12
    T11 --> T12
    T10 --> T13
    T11 --> T13
    T03 --> T14
    T09 --> T14
    T12 --> T15
    T13 --> T15
    T09 --> T16
    T14 --> T16
    T08 --> T17
    T14 --> T17
    T08 --> T18
    T14 --> T18
    T15 --> T18
    T17 --> T18
    T15 --> T19
    T16 --> T20
    T18 --> T20
    T18 --> T21
    T19 --> T21
    T12 --> T22
    T13 --> T22
    T20 --> T22
    T21 --> T22
    T17 --> T23
    T18 --> T23
    T19 --> T23
    T20 --> T23
    T21 --> T23
    T20 --> T24
    T22 --> T25
    T23 --> T25
    T24 --> T25
```

---

## 3. Execution Waves

Tasks within a wave are parallel and touch disjoint files (mod-declaration lines in `src/ui.rs` and `src/ui/smoke.rs` are the only allowed overlap, see section 5 rule 7). Lane order of spec §4.5: A = TASKS 01, 02, 05 to 07, 09 to 13, 15; B = TASKS 03, 04, 08, 14, 16, 17, 18, 20, 24 (B joins the window only after A: TASK-18); C = TASKS 19, 21 (after A); D = TASK-25. TASK-22 and TASK-23 close shared files (keyboard smoke, catalogs) once all lanes have landed.

### Wave 1 — Foundations: split, host core, unregister, shortcuts filter

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-01 | Split ProjectPage::new into main-menu and corner modules (pure move) | ✓ | — |
| TASK-02 | Host core: Owner, HostError, Ordered<T>, slot tables, module and smoke stubs | ✓ | — |
| TASK-03 | FeatureActions handle and unregister | ✓ | — |
| TASK-04 | Shortcuts dialog lists only present actions, plus extra rows | ✓ | — |

### Wave 2 — Hosts and Preferences registry

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-05 | MenuHost over gio::Menu and table_entry | ✓ | TASK-02 |
| TASK-06 | ViewHost: AdwViewStack, switcher and bottom bar, view actions | ✓ | TASK-02 |
| TASK-07 | MarginHost and MarginPane::host | ✓ | TASK-02 |
| TASK-08 | Preferences page registry and dialog presenter | ✓ | TASK-02 |

### Wave 3 — Dispatcher, ProjectPage wiring, row menu

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-09 | BookHosts dispatcher: register, remove_owner, describe | ✓ | TASK-05, TASK-06, TASK-07 |
| TASK-10 | Wire hosts into ProjectPage: MenuHost main menu, ViewHost, ShellHosts, page-stack name | ✓ | TASK-01, TASK-05, TASK-06 |
| TASK-11 | Chapter row menu host: grouped menu on window actions, row activated first | ✓ | TASK-05 |

### Wave 4 — Integration, keyboard report, feature state

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-12 | Join BookHosts in BookPage, install view actions, shortcuts rows, F6 reaches MARGIN | ✓ | TASK-09, TASK-10, TASK-11 |
| TASK-13 | Keyboard smoke: menu report line and report-derived Down counts | ✓ | TASK-10, TASK-11 |
| TASK-14 | FeatureState: reactive registry state, save-first toggling, module contribution | ✓ | TASK-03, TASK-09 |

### Wave 5 — A test net, fixture module, Features page

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-15 | Integrated hosts smoke, A goldens and static host contract tests | ✓ | TASK-12, TASK-13 |
| TASK-16 | Fixture module: test view, MARGIN section, menu entries through the hosts | ✓ | TASK-09, TASK-14 |
| TASK-17 | Features page: switch rows from the registry, revert and toast on failure | ✓ | TASK-08, TASK-14 |

### Wave 6 — Workspace wiring (B) and short corner status (C)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-18 | Workspace wiring: FeatureState, Preferences, win.preferences and Ctrl+, | ✓ | TASK-08, TASK-14, TASK-15, TASK-17 |
| TASK-19 | Short corner status at a narrow desk margin | ✓ | TASK-15 |

### Wave 7 — Contribute hook (B) and labels with Rename (C)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-20 | Contribute hook, Preferences main-menu entry and toggling with a book open | ✓ | TASK-16, TASK-18 |
| TASK-21 | Header-capitalisation labels from one source, and Rename in the row menu | ✓ | TASK-18, TASK-19 |

### Wave 8 — Keyboard steps, Italian catalog, Preferences robustness

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-22 | Keyboard smoke steps: Rename, Preferences, view switching, accessible names | ✓ | TASK-12, TASK-13, TASK-20, TASK-21 |
| TASK-23 | Italian catalog and template for every 6A string | ✓ | TASK-17, TASK-18, TASK-19, TASK-20, TASK-21 |
| TASK-24 | Preferences robustness scenarios: failures, unknown ids, rapid toggles, module off while shown | ✓ | TASK-20 |

### Wave 9 — Mockup check

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-25 | First recorded mockup check, deviation fixes and 6A checkpoint | — | TASK-22, TASK-23, TASK-24 |

---

## 4. Tasks

### TASK-01 — Split ProjectPage::new into main-menu and corner modules (pure move)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-01, NFR-03 (HD-01, assessment I-1)
**Files in scope**: src/ui/project_window.rs; src/ui/project_window/main_menu.rs (new); src/ui/project_window/corner.rs (new); tests/test_shell_hosts.py (new)
**Agent**: gnome-app-developer
**Tech context**: GTK 4 / libadwaita Rust module split, behaviour-preserving move

**Description**:
First commit of lane A (spec 4.4 HD-01). Move code only: `Corner`, `DESK_LABEL_MARGIN`, the label half of `place_status` and `announce` to `project_window/corner.rs`; the primary menu, its `GtkMenuButton` and its two fixed sections (Format, Chapter) to `project_window/main_menu.rs` as `MainMenu::new/button()` (still two fixed sections; the `MenuHost` comes in TASK-10). `project_window.rs` stays the parent module of `project_window/` (as `edit_bridge.rs` and `edit_bridge/` do). No signature, label, widget name or behaviour changes; the 60-line target for `ProjectPage::new` is reached in TASK-10, not here. Out: any host, any new field.

**Test to write first** (TDD):
```
tests/test_shell_hosts.py::test_project_window_is_split (static, no display): asserts project_window/main_menu.rs and project_window/corner.rs exist, project_window/main_menu.rs defines `MainMenu`, project_window/corner.rs defines `Corner` and `DESK_LABEL_MARGIN`, and project_window.rs defines none of `struct Corner` or `const DESK_LABEL_MARGIN`. Fails on the base tree (files absent). Characterisation: record `cargo test --locked --workspace` counts at the base commit before editing; after the move the same counts pass and the stdout of `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` equals tests/golden/smoke-en.txt byte for byte (same with `--features fixture` and smoke-en-fixture.txt).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Both smoke outputs equal their goldens byte for byte; no golden file edited
- [ ] Test counts of `cargo test --locked --workspace` are not lower than at the base commit (record both numbers)
- [ ] `ProjectPage::new` calls `MainMenu::new` and the corner module; no new field or getter is added to `ProjectPage`

---

### TASK-02 — Host core: Owner, HostError, Ordered<T>, slot tables, module and smoke stubs

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-02, FR-07, FR-08, FR-12, FR-15, FR-33, NFR-03 (HD-02, HD-03, HD-04)
**Files in scope**: src/ui/hosts.rs (new); src/ui/hosts/slots.rs (new); src/ui/hosts/ordered.rs (new); src/ui/hosts/view_host.rs, margin_host.rs, menu_host.rs (new, module doc comment only); src/ui.rs (mod lines); src/ui/smoke.rs (mod and call lines); src/ui/smoke/hosts.rs (new runner); src/ui/smoke/hosts/views.rs, margin.rs, dispatch.rs, integrated.rs (new stubs `pub(super) fn run() {}`)
**Agent**: rust-engineer
**Tech context**: GTK-free Rust: ordered registry, slot tables, error enum, Rustdoc with # Errors

**Description**:
Implement the GTK-free contract of spec 5.1: `Owner`, `HostError` (UnknownSlot, DuplicateId, WrongKind), `hosts/slots.rs` (`Slot`, `MAIN_MENU`, `ROW_MENU`, `VIEW_ORDER`, `MARGIN_ORDER`, `PREFERENCES_ORDER`, `VIEW_ACCELERATORS`, `UNRANKED`, `order_of`, host-id constants) with the canonical orders of HD-04, and `hosts/ordered.rs` (`Keyed`, `Ordered<T>`). Slot headings are `gettext` literals inside closures (`Format`, `Chapter`, and the new `Page`). Create the three host files with a module doc comment only, and the hosts smoke runner with stub scenario modules, so that the parallel tasks of Wave 2 to 5 each fill their own file and no two tasks edit one file. The runner is called right after `launch::run()` and prints nothing yet (the golden line comes with TASK-15). Out: BookHosts, any widget.

**Test to write first** (TDD):
```
Unit tests (display-free) in ordered.rs and slots.rs: (1) insert a=20, b=10, c=10 in that order: iteration gives b, c, a and the returned positions are 0, 0, 1. (2) insert of an existing id returns `DuplicateId(id)`, `len()` and order unchanged; same id with another owner is also refused. (3) `remove_owner(Feature("fixture"))` over interleaved Shell and Feature items returns exactly the Feature items in former order, leaves Shell items, a second call returns an empty vec, and an empty list does not panic. (4) two `UNRANKED` items sort after ranked ones in insertion order; `is_empty()` true only before the first insert and after the last removal. (5) `order_of(MARGIN_ORDER, "cards")` < placeholders < darlings < notes-link and `order_of(.., "zzz")` == `order_of(.., "")` == UNRANKED, case-sensitive. (6) `VIEW_ORDER` manuscript = 0 and strictly increasing; `MAIN_MENU` ids unique, ordered page, view, format, chapter, output, app, headings present only for page, format, chapter; `ROW_MENU` ordered edit, order, export, darlings; `PREFERENCES_ORDER` general < page < features < shortcuts; `VIEW_ACCELERATORS` holds nine distinct `<Primary>1`..`<Primary>9` and none appears in `SHORTCUTS`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] `cargo test --locked -p stesura` passes the new unit tests; clippy and fmt are clean
- [ ] Every public item has Rustdoc, with `# Errors` on `insert`
- [ ] Smoke stdout still equals both goldens (the runner prints nothing)

---

### TASK-03 — FeatureActions handle and unregister

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-19, NFR-05 (HD-09)
**Files in scope**: src/ui/feature_actions.rs; src/ui/smoke/preferences.rs (new runner); src/ui/smoke/preferences/unregister.rs, state.rs, features.rs, fixture.rs, wired.rs, toggle.rs, robust.rs (new; only unregister.rs has content, the rest are stubs); src/ui/smoke.rs (mod and call lines)
**Agent**: gnome-app-developer
**Tech context**: GIO action registration/removal on AdwApplicationWindow, accelerator clearing

**Description**:
`register` returns `FeatureActions { names: Vec<&'static str> }`; `FeatureActions::unregister(window, app)` calls `remove_action` and `set_accels_for_action(name, &[])` for exactly those names and is safe to call twice. The closed `FeatureAction` enum stays (HD-10). Create the Preferences smoke runner (called after the hosts runner, prints nothing yet) with stub scenario modules for later tasks. Callers keep compiling unchanged (the returned value is stored by TASK-14). Out: FeatureState, reactive wiring.

**Test to write first** (TDD):
```
Smoke scenario `smoke/preferences/unregister.rs` (compiled under `fixture`, run by `--smoke --features fixture`; the no-module build has no descriptor and is vacuous, which the scenario states in a comment): with the fixture feature on, `register` on a test window adds every fixture action (`lookup_action` finds each) and its accelerators; `unregister` then makes each `lookup_action` None and each accelerator query empty; a second `unregister` changes nothing; `register` again adds each name exactly once, run with `G_DEBUG=fatal-criticals` so a duplicate `add_action` aborts. Fails before (no handle, no `unregister`).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] The scenario passes in the fixture smoke; the plain smoke still equals smoke-en.txt
- [ ] Existing `a_feature_cannot_take_a_shell_accelerator` and the other feature_actions tests pass in both `--no-default-features` and `--all-features` runs

---

### TASK-04 — Shortcuts dialog lists only present actions, plus extra rows

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-35, FR-32
**Files in scope**: src/ui/shortcuts_dialog.rs; src/ui/navigation_actions.rs (`show_shortcuts` only)
**Agent**: gnome-app-developer
**Tech context**: AdwShortcutsDialog construction, pure row filter

**Description**:
Add `ExtraShortcut { label, accelerator, section }` and a pure `visible_rows(table, extras, is_present)` that keeps table entries whose action is present, appends extras per `Section` and drops empty sections; `build(table, extras, is_present)` uses it. `show_shortcuts` passes the window's `lookup_action` (and the application's for `app.*`) as `is_present` and, as extras, the accelerators of the feature actions the registry offers. View-action extras are added by TASK-12. Out: new table entries (TASK-18).

**Test to write first** (TDD):
```
Unit tests on `visible_rows` with a four-entry fixture table: `is_present` false for `win.preferences` gives no Preferences row; true gives one row in its section; an extra row appears in its section after the table rows; a section whose entries are all absent and with no extra is dropped; an empty extras slice changes nothing against today's output for the shipped `SHORTCUTS` (all present). Fails before (function absent).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Opening the shortcuts window in the shipped build lists exactly the rows of today (same smoke output)
- [ ] No row is listed for an action the window lacks

---

### TASK-05 — MenuHost over gio::Menu and table_entry

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-12, FR-15, FR-16, FR-26, FR-33 (HD-06, HD-12)
**Files in scope**: src/ui/hosts/menu_host.rs
**Agent**: rust-engineer
**Tech context**: gio::Menu section linking, hidden-when attribute, GLib-only (no display)

**Description**:
Implement `MenuEntry`, `MenuHost::new(slots)/model/add/remove_owner/sections` and `table_entry(table, action, order, hide_when_disabled)` per spec 5.1. A section is linked into the root `gio::Menu` at its slot position only when it gets its first entry and unlinked when it becomes empty (no empty section, no separator). Section headings come from the slot table. `table_entry` labels from `ShortcutEntry::label` and panics (documented `# Panics`) for an action not in the table. Out: widgets, popovers.

**Test to write first** (TDD):
```
Display-free unit tests: (1) empty host: `model().n_items()` == 0; first `add("format", e)` makes it 1, linked at slot position; registering output, format, chapter in that order lists format, chapter, output. (2) heading attribute (`label`) set only for slots that have one. (3) `add("no-such", e)` returns `UnknownSlot("no-such")` and a duplicate id in a section returns `DuplicateId`; `sections()` and `model()` equal their prior state. (4) `remove_owner` of the only entry unlinks the section (count drops by one), a section with a Shell entry stays, returned count equals removed entries. (5) `hide_when_disabled: true` gives `hidden-when = action-disabled`, false does not; `target` becomes the string action target. (6) for every action in `SHORTCUTS`, `table_entry` label and action equal the table's; `#[should_panic(expected = "win.nope")]` for an unknown action.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] All unit tests pass without a display
- [ ] Rustdoc with `# Errors` and `# Panics` present

---

### TASK-06 — ViewHost: AdwViewStack, switcher and bottom bar, view actions

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-02, FR-03, FR-04, FR-05, FR-06, FR-35 (HD-13)
**Files in scope**: src/ui/hosts/view_host.rs; src/ui/smoke/hosts/views.rs
**Agent**: gnome-app-developer
**Tech context**: AdwViewStack, AdwViewSwitcher, AdwViewSwitcherBar, AdwWindowTitle in an AdwHeaderBar

**Description**:
Implement `ViewItem`, `Centre`, `ViewChrome`, `view_chrome(count, compact)` and `ViewHost` (stack named `view-host`, switcher and bar created lazily and put in the tree only from the second view; `remove_owner` shows Manuscript and focuses its target first; `set_compact`; `install_actions/uninstall_actions` for `win.show-view` (string parameter) and `<Primary>1..9` by position only while count >= 2; `shortcuts()` rows; `ids()`). The Manuscript view cannot be removed by a feature owner. The widget is tested standalone on a test header and toolbar; wiring into `ProjectPage` is TASK-10. Out: the Notes/Outline/Darlings views.

**Test to write first** (TDD):
```
Pure unit test `view_chrome`: (0,false), (1,false), (1,true) give Title and no bar; (2,false), (9,false) give Switcher and no bar; (2,true), (9,true) give Title with the bar; count 0 does not panic. Smoke scenario `smoke/hosts/views.rs` on a standalone header and toolbar: one view -> window title only, no `AdwViewSwitcher` or `AdwViewSwitcherBar` (walk by type name), no `show-view` action; add `test-view` (order 20) -> switcher with two buttons, `show-view` present, `<Primary>1` and `<Primary>2` bound; `set_compact(true)` -> bar revealed, centre title; remove_owner while `test-view` is visible -> Manuscript shown, text focus target focused, switcher, bar, action and accelerators gone, a second `remove_owner` returns 0; duplicate id returns `DuplicateId` and the first page is unchanged; `win.show-view` with `"no-such"` or an integer changes nothing and logs no GLib critical. Fails before (module is a stub).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Scenario passes under xvfb-run -a dbus-run-session; plain smoke stdout unchanged
- [ ] Widget name `view-host` is set exactly once, in view_host.rs
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.1 (One view only, Centre, compact switcher bar), §6.9 names.

---

### TASK-07 — MarginHost and MarginPane::host

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-07, FR-08, FR-09, FR-11
**Files in scope**: src/ui/hosts/margin_host.rs; src/ui/margin_pane.rs; src/ui/smoke/hosts/margin.rs
**Agent**: gnome-app-developer
**Tech context**: GtkBox section host below the MARGIN header, pane-heading style

**Description**:
Implement `MarginSection` and `MarginHost` (container below the chapter title and word count header, hidden while empty; sections ordered by `MARGIN_ORDER`, unknown ids last by insertion; headings use the `pane-heading` style class). `MarginPane::host()` returns it; `refresh(title, words)` is unchanged. A registration lives as long as its `MarginPane`, i.e. one book window (HD-02); say so in the Rustdoc. Out: the actual Cards, Placeholders, Darlings and notes sections (M7, M14).

**Test to write first** (TDD):
```
Smoke scenario `smoke/hosts/margin.rs` on a standalone `MarginPane`: no section -> header shows, container `get_visible()` false, no child with a heading label, no `GtkListBox` placeholder row; register placeholders, cards, unknown-x, notes-link, darlings in that order -> displayed cards, placeholders, darlings, notes-link, unknown-x, each heading with class `pane-heading`; duplicate id returns `DuplicateId` and one section shows; `remove_owner` of all sections hides the container again (height 0, no gap); `remove_owner` twice returns the count then 0. Fails before (stub).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Scenario passes; MARGIN looks as today with no section registered
- [ ] No colour or pixel literal outside `style.rs`
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.3 Side panes (type.pane-heading, 12 px start, 18 px top), UX-14.

---

### TASK-08 — Preferences page registry and dialog presenter

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-18, FR-22, FR-23 (HD-14)
**Files in scope**: src/ui/preferences.rs (new); src/ui/preferences/ (new directory, features_page.rs is added by TASK-17); src/ui.rs (mod line)
**Agent**: gnome-app-developer
**Tech context**: AdwPreferencesDialog, ordered page registry, focus return

**Description**:
Implement `PreferencesPageItem` and `Preferences` (`new/add_page/has_content/page_ids/present`) on `Ordered` with `PREFERENCES_ORDER`. `present` builds a fresh `AdwPreferencesDialog` from the pages each time, records the window's focus widget first and grabs it back on `closed` (HD-14); a second `present` while one is open opens no second dialog. A page's `build` closure is called only by `present`. Out: the Features page (TASK-17), the window wiring and `win.preferences` (TASK-18).

**Test to write first** (TDD):
```
Display-free unit tests: `has_content()` false on `Preferences::new()`, true after one `add_page`; `page_ids()` lists a page at order 100 before Features at 300 and an unranked id last; a second page with an existing id returns `DuplicateId`, `page_ids()` unchanged, and neither call invoked the `build` closure (a counter stays 0). Dialog behaviour (focus return, no second dialog) is asserted by the wired scenario of TASK-18; note this in the task report. Fails before (module absent).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Unit tests pass without a display
- [ ] Rustdoc states that the dialog is rebuilt on every `present` and why (stored state shown fresh)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.9 (AdwPreferencesDialog), §6.1 (Esc returns the caret).

---

### TASK-09 — BookHosts dispatcher: register, remove_owner, describe

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-05, TASK-06, TASK-07
**Spec refs**: FR-11, FR-33 (HD-03)
**Files in scope**: src/ui/hosts.rs; src/ui/smoke/hosts/dispatch.rs
**Agent**: rust-engineer
**Tech context**: Rust enum dispatch over four hosts, slot-id parsing, all-or-nothing errors

**Description**:
Add `HostItem`, `BookHosts { views, margin, main_menu, row_menu }` (Clone shares), `register(slot, item)` (slot ids `view`, `margin`, `main-menu.<section>`, `row-menu.<group>`), `remove_owner(owner)` over the four hosts, `describe()` and `HostsReport` deriving `Debug, PartialEq` (spec OQ-24a). An error changes no host. No host file names a feature or a module id (FR-33).

**Test to write first** (TDD):
```
Smoke scenario `smoke/hosts/dispatch.rs` over standalone hosts: a view to `"view"`, a margin item to `"margin"`, an entry to `"main-menu.output"` and to `"row-menu.export"` each succeed and `describe()` lists them; `"no-such-host"`, `"main-menu.no-such"` and `"row-menu"` (no group) return `UnknownSlot`; a view item to `"row-menu.edit"` returns `WrongKind`; a duplicate id returns `DuplicateId`; after each failure `describe()` equals the report taken before the call; `remove_owner` returns the sum of removed items and a second call 0. Fails before (no `BookHosts`).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Scenario passes; `HostsReport` derives `PartialEq` and `Debug`
- [ ] No `"fixture"` string or `cfg(feature = "fixture")` in hosts.rs or hosts/*

---

### TASK-10 — Wire hosts into ProjectPage: MenuHost main menu, ViewHost, ShellHosts, page-stack name

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-01, TASK-05, TASK-06
**Spec refs**: FR-01, FR-02, FR-03, FR-04, FR-15, FR-16, FR-30, FR-36, NFR-03 (HD-01, HD-11)
**Files in scope**: src/ui/project_window.rs; src/ui/project_window/main_menu.rs; src/ui/project_window/corner.rs; src/ui/window.rs (one line: `page_stack.set_widget_name("page-stack")`); src/ui/book_shell.rs (menu registration only); src/ui/book_page.rs (carry `ShellHosts`); src/ui/smoke/launch.rs; tests/test_shell_hosts.py
**Agent**: gnome-app-developer
**Tech context**: AdwHeaderBar centre switching, breakpoint handler, GtkMenuButton model from a MenuHost

**Description**:
Second commit of lane A. `MainMenu` owns a `MenuHost(MAIN_MENU)`; `ProjectPage::new` returns `(ProjectPage, ShellHosts { views, main_menu })`, builds the `ViewHost` (header centre, toolbar), registers Manuscript (id `manuscript`, owner Shell, order 0, focus target the text view) and the compact breakpoint handler sets its cell, calls `ViewHost::set_compact` then re-runs the corner placement (the setters repeated as the assessment requires). Remove `format_section()/chapter_section()`; `book_shell.rs` registers the Format and Chapter sections through `table_entry` into `ShellHosts.main_menu` (replacing `fill_menu`), so the menu content is unchanged. `launch.rs` drops `find_stack` and resolves `page-stack` by `find_named`, panicking with a message that contains `page-stack` when absent. `ProjectPage::new` body at most 60 lines. Out: BookHosts join (TASK-12).

**Test to write first** (TDD):
```
tests/test_shell_hosts.py: (a) `test_project_page_new_size`: brace-counted body of `ProjectPage::new` <= 60 lines and a fixture source of 61 lines fails; (b) project_window.rs defines neither `format_section` nor `chapter_section`; (c) `test_launch_lookup`: launch.rs has no `find_stack`, contains `page-stack`, window.rs calls `set_widget_name("page-stack")`, and `"view-host"` appears once in view_host.rs. Behavioural: with one view the widget tree holds an `AdwWindowTitle` with the book title and no switcher or bar, and the main-menu model lists exactly `format` and `chapter` with today's entries; both smoke stdouts still equal the goldens. Fails before (a)(b)(c).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Both smoke outputs equal their goldens; the keyboard smoke (`xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py`) still passes with its current `MENU_DOWNS`
- [ ] project_window unit tests (5, pure layout) and corner_status tests (11) pass unedited
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.1 (One view only, header centre, compact), §6.2 (compact corner status in the subtitle).

---

### TASK-11 — Chapter row menu host: grouped menu on window actions, row activated first

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-05
**Spec refs**: FR-12, FR-13, FR-14 (HD-06, HD-07)
**Files in scope**: src/ui/book_pane.rs; src/ui/book_pane/row_menu.rs (new)
**Agent**: gnome-app-developer
**Tech context**: GtkPopoverMenu on a ListBox row; secondary click, long press, Menu key, Shift+F10

**Description**:
`RowMenu` owns a `MenuHost(ROW_MENU)`; `BookPane::row_menu_host()` exposes it. The pane registers the group `order` (Move Up, Move Down, via `table_entry` with `hide_when_disabled`) so today's behaviour holds; the `edit` group (Rename) comes in TASK-21. Entries use `win.move-chapter-up` and `win.move-chapter-down` (whose sensitivity `ChapterActions` keeps); remove the pane-local `book.move-up`/`book.move-down` actions and their `State` fields. Opening the menu on a row first activates that row (same path as `row_activated`) and then pops up at the row; opens by secondary click, long press, Menu key and Shift+F10; no menu on the empty area below the last row. No Page Kind…, Export Chapter… or Move to Darlings entry exists.

**Test to write first** (TDD):
```
Display-free unit tests on the `RowMenu` model: with only the shell registered the model has exactly one section (`order`) with two entries whose actions are `win.move-chapter-up` and `win.move-chapter-down` and whose `hidden-when` is `action-disabled`; no action name in the model starts with `book.`; registering a test entry in the empty group `export` adds a second section after `order` and the three absent items stay absent; removing it unlinks the section. The popover behaviour (targeting the clicked row, no stray separator on a one-chapter book) is asserted by TASK-15. Fails before (module absent, `book.*` actions present).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] book_pane tests (9) updated and passing
- [ ] No reference to `book.move-up` or `book.move-down` remains
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.3 Row menu, mockup 08 (group order, separators between groups only).

---

### TASK-12 — Join BookHosts in BookPage, install view actions, shortcuts rows, F6 reaches MARGIN

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-09, TASK-10, TASK-11
**Spec refs**: FR-05, FR-10, FR-11, FR-35
**Files in scope**: src/ui/book_page.rs; src/ui/book_shell.rs; src/ui/navigation_actions.rs (`show_shortcuts` extras and the F6 region list only); src/ui/smoke/hosts/integrated.rs
**Agent**: gnome-app-developer
**Tech context**: Composition of per-book hosts, GIO action install/uninstall, F6 region cycle

**Description**:
`BookPage` gets `pub hosts: BookHosts` built from `ShellHosts`, `MarginPane::host()` and `BookPane::row_menu_host()` (replacing the temporary `ShellHosts` field of TASK-10). `BookShell::install` installs `ViewHost::install_actions` and `uninstall` removes them; hosts die with the book window (HD-02). `show_shortcuts` adds `ViewHost::shortcuts()` rows. F6 decision [ASSUMED, see Spec gaps]: the MARGIN root stays an F6 region whenever the MARGIN pane is open (as today), so a registered section is reached by F6 then Tab; the region list of the keyboard smoke is unchanged. Out: smoke goldens (TASK-15).

**Test to write first** (TDD):
```
Smoke scenario (`smoke/hosts/integrated.rs`, function `joined`) in a real book window: `BookPage.hosts.describe()` lists views [`manuscript`], margin [], main menu sections [format, chapter], row menu [order]; registering `test-view` makes `win.show-view` exist and the shortcuts-dialog row list include one row per view, removing it removes both; registering a focusable `test-sec` and pressing F6 from BOOK lands on the MARGIN root (`focus margin-pane`) with the cycle order corner-status, book-pane, margin-pane, header-bar unchanged; closing book A and opening book B gives a B whose `describe()` holds no `test-sec` or `test-view` (FR-11). Extend the existing pure region-cycle unit tests so the order is asserted. Fails before (no `hosts` field).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Keyboard smoke F6 steps pass unchanged
- [ ] No host is global: `grep` finds no `static` or `thread_local` registry under src/ui/hosts
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.1 (Ctrl+1…, F6 regions, panes mirror the caret).

---

### TASK-13 — Keyboard smoke: menu report line and report-derived Down counts

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-10, TASK-11
**Spec refs**: FR-34, NFR-01 (HD-11, EC-23, OQ-22, OQ-24c)
**Files in scope**: src/ui/smoke/keyboard.rs; tests/keyboard_smoke.py
**Agent**: test-writer-fixer
**Tech context**: Python xdotool keyboard smoke and the Rust report mode

**Description**:
In the keyboard report mode, connect `show` of the popover of the button named `main-menu` and of the row-menu popover and print `menu <action>[!],…` (items in display order, `!` for disabled or hidden). In `keyboard_smoke.py`: add the pure function `menu_down_count(line, action)` (index among the enabled items; absent or disabled action raises `SmokeFailure` naming it), delete `MENU_DOWNS`, derive every count in `menu_steps` from the last `menu` line, add a row-menu step (Shift+F10 on a focused BOOK row, check the menu opens; Rename itself is TASK-22), and introduce `EXTRA_ACTIONS = ()` with the changed `test_should_list_exactly_the_actions_of_the_shortcut_table` comparing `ACTIONS` with `sorted(table) + EXTRA_ACTIONS`. Verify that Shift+F10 opens the row menu before anything relies on it (assessment note).

**Test to write first** (TDD):
```
Python unit tests (no display): `menu_down_count("menu win.bold,win.italic,win.strike!,win.flush", "win.flush")` == 2 and for `win.bold` == 0; an action absent raises `SmokeFailure` whose message contains the action; a disabled action raises; a line with a new section inserted before the item raises its count by the number of enabled inserted items with no literal changed; `MENU_DOWNS` no longer exists; a regression test builds today's line (Format 7 items, Rename, New Chapter, Move Up, Move Down, Split Chapter, Merge With Previous Chapter, Delete Chapter; caret in last chapter so Move Down disabled) and asserts the counts 3, 4, 5, 6, 10, 11, 12 for strike, flush, poetry, body-paragraph, split-chapter, merge-previous, delete-chapter (today's literals). Then the full keyboard smoke run passes.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] `python3 -m unittest` over tests/keyboard_smoke.py unit classes passes; the xdotool run passes under xvfb-run -a dbus-run-session
- [ ] A deliberate extra name in `ACTIONS` with no step makes a unit test fail naming it (then removed)

---

### TASK-14 — FeatureState: reactive registry state, save-first toggling, module contribution

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-03, TASK-09
**Spec refs**: FR-19, FR-20, FR-21, NFR-05, NFR-06 (HD-09, HD-10)
**Files in scope**: src/ui/feature_state.rs (new); src/ui/feature_modules.rs (new, `MODULES` empty without `fixture`); src/ui.rs (mod lines); src/ui/smoke/preferences/state.rs
**Agent**: gnome-app-developer
**Tech context**: Rust RefCell state owner, stesura-core FeatureStates and save_library_state, GIO action re-registration

**Description**:
`FeatureState::new/registry/enabled/set/contribute` and `ToggleContext` per spec 5.1. `set` clones the state, applies the flag, calls `Library::save_library_state` first, and only after `Ok` swaps the state, `unregister`s then re-`register`s the actions and updates the open book's hosts (`module.install` or `remove_owner(Feature(id))`); on any core error nothing changes and the error is returned. `new` keeps the default state on a read error and returns the error for the caller to print (nothing is written). `contribute` installs every enabled compiled module from `MODULES` all-or-nothing (on a `HostError` that module's items are removed again, a `g_warning!` is logged and the next module still installs). No observer list. Core unchanged (HD-05). Out: the switch UI (TASK-17), window wiring (TASK-18), the fixture module (TASK-16).

**Test to write first** (TDD):
```
Smoke scenario `smoke/preferences/state.rs` (fixture build): on a synthetic library whose `library.toml` also holds `zz-unknown = true` and `zz-other = false`, `set("fixture", true)` writes `fixture = true` and both unknown keys unchanged (read back through the core), registers the fixture actions once, and `set("fixture", false)` removes them; after the file is changed outside the process, `set` returns `ExternalChange`, the stored state, the actions and the file bytes are unchanged; `set("nope", true)` returns `UnknownFeature` and writes nothing; `contribute` with a test module whose second registration is a duplicate id returns `Err`, leaves `describe()` equal to its prior report and lets a second well-formed module install. Non-fixture build: `new` on a library with a damaged `library.toml` returns the default state plus the error and leaves the bytes unchanged. Fails before (module absent).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Smoke scenarios pass in the plain and the fixture runs
- [ ] `stesura-core` untouched; core test count not lower
- [ ] No lock or `RefCell` borrow is held across a GTK callback (visible in the function, AGENTS 2.4)

---

### TASK-15 — Integrated hosts smoke, A goldens and static host contract tests

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-12, TASK-13
**Spec refs**: FR-02 to FR-16, FR-32, FR-33, FR-36, FR-37, NFR-03, NFR-04, NFR-07
**Files in scope**: src/ui/smoke/hosts/integrated.rs; src/ui/smoke/hosts.rs; src/ui/smoke/launch.rs; tests/golden/smoke-en.txt; tests/golden/smoke-en-fixture.txt; tests/test_shell_hosts.py; and, for a defect the scenarios expose, the lane-A files of TASKS 06 to 12 (each fix logged in section 6 first)
**Agent**: test-writer-fixer
**Tech context**: GTK smoke scenarios over a real book window, golden diff, Python static contract tests

**Description**:
Complete the A-lane test net in a real book window (lane A closes with this task): the scenarios of spec 7.2 "Hosts smoke" not yet covered by TASKS 06 to 12 (one view, second view with compact bottom bar, MARGIN host in the window, main-menu host sections linked and unlinked, row-menu targeting by secondary click, long press (xdotool, 1.0 s), Menu key and Shift+F10 on row 3 while the caret is in chapter 1, first/last row Move Up/Down absent, one-chapter book with no separator, no Page Kind…/Export Chapter…/Move to Darlings, per-book scope, `register` at unknown slots), the negative launch check (a tree with a `gtk::Stack` but no `page-stack` makes the lookup return None and the scenario panic with `page-stack` in the message), the NFR-04 measurement (window build with 20 registered test entries vs none, 30 builds each, p95 difference to stderr only), and the runner's single stdout line `Shell hosts: views, MARGIN sections and menus register by id and order, and nothing shows while empty` added to both goldens right after the Launch line (the diff reviewed by hand and quoted in the report). Add the static tests of 7.1: host files closed to modules (no `"fixture"`, no `cfg(feature = "fixture")` in hosts.rs or hosts/*), token discipline (no `#rgb`, `rgb(`, `rgba(` or pixel literal in new files outside style.rs), no per-keystroke work (no `connect_changed`, `connect_insert_text`, `connect_delete_range` in hosts/* or preferences*). A defect found is fixed only after a section 6 entry, in the owning lane-A file.

**Test to write first** (TDD):
```
These tests are the deliverable and are authored first: each scenario named above asserts the listed outcome (for example, `remove_owner(Feature("t"))` with `test-view` visible restores Manuscript with the caret offset, selection bounds and scroll value equal to their values before; a secondary click below the last row opens no menu). Python: a fixture host source containing `"fixture"` fails the closed-host test and one containing `#fff` fails the token test, each naming the file. Expected before: the hosts line is absent from the goldens and the new static tests pass or fail only on real defects, which are then fixed.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Plain and fixture smoke stdout equal the updated goldens, each diff quoted once in the report
- [ ] All scenarios pass under xvfb-run -a dbus-run-session; `python3 tests/test_shell_hosts.py` passes
- [ ] With no optional module the tree dump holds no switcher, no MARGIN section, no extra main-menu or row-menu entry, no Preferences entry (FR-32)

---

### TASK-16 — Fixture module: test view, MARGIN section, menu entries through the hosts

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-09, TASK-14
**Spec refs**: FR-32, FR-33 (HD-10, EC-21)
**Files in scope**: src/ui/fixture_module.rs (new, `fixture` feature only); src/ui/feature_modules.rs; src/ui/smoke/preferences/fixture.rs
**Agent**: gnome-app-developer
**Tech context**: cfg(feature = "fixture") UI contribution via BookHosts::register

**Description**:
The fixture module `UI: ModuleUi { feature_id: "fixture", install }` registers, with owner `Feature("fixture")` and only through `BookHosts::register`, one view (`fixture-view`, order 20, a focusable widget), one MARGIN section, one entry in `main-menu.output` and one in `row-menu.export`. `feature_modules.rs` lists it under `#[cfg(feature = "fixture")]`. Labels are plain id constants, not user text, so `tests/test_catalogs.py` passes unchanged; if the gate objects, the fixture module is added to its existing excluded-module list and a section 6 entry says so. No file under hosts/ or preferences.rs is edited.

**Test to write first** (TDD):
```
Smoke scenario `smoke/preferences/fixture.rs` (fixture build): with the module enabled in `library.toml` a book opens with the four contributions present once each (`describe()`), the switcher visible; `remove_owner(Feature("fixture"))` removes exactly the four, leaving Manuscript, Format, Chapter and Move Up/Down; opening book A then B yields no duplicate-id error. `git diff --stat` of the task lists no file under src/ui/hosts/ or preferences.rs (FR-33 evidence). Fails before (module absent).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Plain build has no fixture symbol (`cargo build --no-default-features` finds none)
- [ ] `python3 tests/test_catalogs.py` scan section passes

---

### TASK-17 — Features page: switch rows from the registry, revert and toast on failure

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-08, TASK-14
**Spec refs**: FR-17, FR-19, FR-20, FR-21, NFR-02, NFR-06
**Files in scope**: src/ui/preferences/features_page.rs (new); src/ui/preferences.rs (mod line); src/ui/smoke/preferences/features.rs
**Agent**: gnome-app-developer
**Tech context**: AdwPreferencesPage, AdwPreferencesGroup, AdwSwitchRow, AdwToast

**Description**:
`features_page(state, ctx)` returns None when the registry offers no descriptor on GnomeDesktop (no module compiled); otherwise one `AdwPreferencesPage` with one group "Optional Features" (gettext) and one `AdwSwitchRow` per offered descriptor, title and subtitle from its translated msgids, no "All Features" row and no row for ids the build does not know (OQ-09). The `notify::active` handler calls `FeatureState::set`; on error the row returns to its stored position with the handler blocked (one handler invocation, never two) and an `AdwToast` shows `error_text::message` (no path). A handler counter is exposed to the smoke (OQ-24e). Opening the page writes nothing.

**Test to write first** (TDD):
```
Unit: in the build without modules `features_page(..)` returns None. Smoke `smoke/preferences/features.rs` (fixture build): the page holds one group titled "Optional Features" with one switch row whose title and subtitle equal the descriptor's translated msgids and no row for `zz-unknown`; flipping on and off writes `library.toml` accordingly and leaves unknown keys unchanged; with the file changed outside the app the flip returns the switch to its stored position, the counter reads 1, a toast is queued with a path-free text and the external bytes stay; the bytes and mtime of `library.toml` are equal before opening and after the dialog is presented. Fails before (module absent).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Scenarios pass in the fixture smoke; plain smoke unchanged
- [ ] Every switch row has a non-empty accessible name (title)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.9 (AdwPreferencesDialog, Features page), §6.8 (CANON GAP OQ-20: toast vs banner stays recorded), mockup 21.

---

### TASK-18 — Workspace wiring: FeatureState, Preferences, win.preferences and Ctrl+,

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-08, TASK-14, TASK-15, TASK-17
**Spec refs**: FR-18, FR-23, FR-32, FR-35, NFR-06 (HD-14, EC-04, EC-09)
**Files in scope**: src/ui/window.rs; src/ui/accelerators.rs (`win.preferences` entry and tests only); src/ui/smoke/preferences/wired.rs
**Agent**: gnome-app-developer
**Tech context**: AdwApplicationWindow Workspace composition, GIO action, accelerators table

**Description**:
`Workspace` replaces `registry` and `library_state` with `Rc<FeatureState>` and gets a `Preferences` into which the Features page is registered when `features_page` returns Some. `win.preferences` is installed only when `Preferences::has_content()` and presents the dialog; `FeatureState::new` is called at window build, a read error is printed once to stderr as today and never written over the file. Add the table entry `win.preferences` (`<Primary>comma`, `Scope::Window`, `Section::General`, label "Preferences"). The main-menu entry and the contribute hook are TASK-20 (after this, because they use this task's state).

**Test to write first** (TDD):
```
Unit in accelerators.rs: `SHORTCUTS` holds one `win.preferences` with `<Primary>comma`, Window scope, General section; `the_shipped_table_is_valid` and `every_action_of_the_specification_is_present` (updated to expect it) pass; no entry uses `<Primary>1`..`<Primary>9`. Smoke `smoke/preferences/wired.rs`: plain build -> `lookup_action("preferences")` None, no `AdwPreferencesDialog` in the tree, the shortcuts dialog has no Preferences row; fixture build -> action present, activating it opens exactly one dialog (a second activation opens none), Esc closes it and the focus widget recorded at open holds the focus with the caret unchanged; closing the window with the dialog open closes it and runs the close guard; damaged `library.toml` at start -> window opens with all modules off, stderr holds the read-error message, Preferences opens, file bytes unchanged. Fails before.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Both smoke runs pass; no golden edited here (lines come with TASK-20)
- [ ] Ctrl+, in the no-module build prints nothing and opens nothing
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.9, §6.1 (Esc returns the caret).

---

### TASK-19 — Short corner status at a narrow desk margin

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-15
**Spec refs**: FR-28, FR-29, FR-30, FR-31 (OQ-05, OQ-16 I-7, I-8)
**Files in scope**: src/ui/corner_status.rs; src/ui/project_window/corner.rs; src/ui/project_window.rs (constants import, `set_desk_margin`); src/ui/book_editor.rs (one call in the layout listener); src/ui/smoke/alignment.rs (new runner); src/ui/smoke/alignment/corner.rs (new); src/ui/smoke.rs (mod and call lines)
**Agent**: gnome-app-developer
**Tech context**: Pure decision function plus thin widget applier; GtkLabel natural width; live-region announcement

**Description**:
Lane C starts here, after lane A (TASK-15) is complete. Add to `corner_status.rs`: `COMPACT_BREAKPOINT_SP` (one definition; remove the duplicate, I-7), `DESK_LABEL_MARGIN` moved from the corner module, `CornerForm`, `corner_form(desk_margin_px, full_label_px)` (Short when margin < full + 2 × `DESK_LABEL_MARGIN`, strict) and `CornerText.right_short` (the save-state label alone until M14); fix the stale comment (I-8). `ProjectPage::set_desk_margin(px)` is called from `BookEditor`'s existing layout listener with the free desk width at the right of the visible sheet; `set_status` measures the full label once per text change into a `Cell`. The desk label shows right or right_short; the pane footer and the compact subtitle always use the full text; the left label never moves. Add an observable sink for `announce` in the report mode (OQ-24b) and keep announcements independent of the form. The new breakpoint setter repeats the pane setters (only the last matching breakpoint applies).

**Test to write first** (TDD):
```
Unit tests in corner_status.rs: `corner_form` with full 200: margin 224 -> Full, 223 -> Short, 0 and negative -> Short, 10000 -> Full; full 0: 24 -> Full, 23 -> Short; `i32::MAX` and `i32::MIN` for full do not overflow (Short for MAX at any margin below it); `right_short` for saved, saving, failed has no digit, is non-empty, differs between saved and failed, and `left` equals the full form's `left`; `COMPACT_BREAKPOINT_SP == 600`, `DESK_LABEL_MARGIN == 12` and the existing `breakpoints_are_strict_lower_bounds`, `placement_is_header_subtitle_below_600_sp`, `subtitle_joins_both_corners` pass unedited. Smoke `smoke/alignment/corner.rs` (asserts only, no stdout): 1440 x 900, BOOK open, MARGIN closed -> `set_desk_margin(full + 24)` keeps the full label, `set_desk_margin(full + 23)` gives the short form, the left label's allocation x unchanged; zoom change re-evaluates; opening MARGIN moves the full right label to the pane footer; a forced save failure while short shows "Not saved", the banner, and exactly one recorded announcement, none on a later form change; a second view registered with width 400 x 860 keeps the full corner status in the header subtitle. Fails before. Static test in tests/test_shell_hosts.py is added by TASK-21.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Both smoke outputs unchanged; the compact layout still shows the subtitle
- [ ] Each of `COMPACT_BREAKPOINT_SP` and `DESK_LABEL_MARGIN` has exactly one definition under src/
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.2 (corner status, short form, page.ink-muted, live region), §6.1 compact, §6.8 save banner.

---

### TASK-20 — Contribute hook, Preferences main-menu entry and toggling with a book open

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-16, TASK-18
**Spec refs**: FR-18, FR-19, FR-20, FR-21, FR-32, FR-37, NFR-05, NFR-06 (EC-13, EC-14)
**Files in scope**: src/ui/book_lifecycle.rs; src/ui/window.rs (only to hand the open book hosts to `ToggleContext`); src/ui/smoke/preferences/toggle.rs; src/ui/smoke/preferences.rs (print lines); tests/golden/smoke-en.txt; tests/golden/smoke-en-fixture.txt
**Agent**: gnome-app-developer
**Tech context**: Book open/close lifecycle, per-book hosts, main-menu app section, golden lines

**Description**:
When a book opens, `FeatureState::contribute(&hosts)` installs the enabled modules (a failure is logged with `g_warning!`, the book still opens) and, only when `Preferences::has_content()`, the Preferences entry is registered through `BookHosts.main_menu` in section `app` (owner Shell, `table_entry` of `win.preferences`) - never through a `ProjectPage` field. A toggle with a book open updates its hosts through `ToggleContext.hosts`; with none, only the actions change. Print the two golden lines: plain build `Preferences: absent with no optional module`; fixture build `Preferences: the Features page switches the fixture module and keeps unknown ids` (diff reviewed by hand and quoted). Measure the toggle-to-actions time for 30 flips and print the p95 to stderr only (NFR-05).

**Test to write first** (TDD):
```
Smoke `smoke/preferences/toggle.rs`: plain build -> the main-menu model holds no Preferences entry and exactly sections format and chapter; fixture build, no book open -> toggle on writes `fixture = true`, actions registered at once, then opening a book shows the four fixture contributions and the Preferences entry in the menu; toggle off with the book open removes the four and the actions; toggle while no book is open leaves `ctx.hosts` None and the next book reads the current state. Golden diff of both files shows exactly the two new lines. Fails before (no hook).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Both smoke stdouts equal the updated goldens
- [ ] Preferences entry appears in the main menu only while a page has content
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.1 main menu, §6.9; mockup 12 (CANON GAP OQ-10, OQ-18 recorded, not fixed here).

---

### TASK-21 — Header-capitalisation labels from one source, and Rename in the row menu

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-18, TASK-19
**Spec refs**: FR-24, FR-26, FR-27, FR-14 (HD-07, HD-12, OQ-19)
**Files in scope**: src/ui/accelerators.rs (labels and tests); src/ui/book_pane.rs; src/ui/book_pane/row_menu.rs; src/ui/project_window.rs (pane toggle tooltips from the table); src/ui/smoke/alignment/rename.rs (new); src/ui/smoke/alignment.rs (mod line); tests/test_shell_hosts.py
**Agent**: gnome-app-developer
**Tech context**: Shortcut table as the single label source, gettext literals in closures, RenamePopover reuse

**Description**:
Change only the labels in the shortcut table (no action name changes) to: Rename, New Chapter, Move Up, Move Down, Split Chapter, Merge With Previous Chapter, Delete Chapter, Strikethrough, Flush Paragraph, Poetry, Body Paragraph, Preferences. Menus, the row menu, the BOOK pane add row and the shortcuts window read `ShortcutEntry::label`; the pane toggle tooltips read the table entries of `win.toggle-book-pane` and `win.toggle-margin-pane` (the duplicate msgids "Show or hide the Book pane" / "...book pane" go). Register the row-menu group `edit` (`win.rename-chapter` labelled "Rename", order 100, before `order`) in `RowMenu`. Rename uses the existing `win.rename-chapter` and its `RenamePopover` opened for the row's chapter after the row is activated (HD-07, CANON GAP FR-27 owner-confirmed at mockup 08). Italian msgstrs come with TASK-23.

**Test to write first** (TDD):
```
Unit in accelerators.rs: a test helper `header_capitalisation` accepts New Chapter, Move Up, Move Down, Merge With Previous Chapter, Delete Chapter, Split Chapter, Preferences, rejects New chapter, Move up, Merge with previous chapter and an all-lower label, accepts a lower-case three-letter preposition inside a label but not first or last; every Format and Chapters entry and `win.preferences` passes; labels of rename, new-chapter, move-up, move-down equal Rename, New Chapter, Move Up, Move Down; no label empty. tests/test_shell_hosts.py: the source holds one tooltip msgid source for the two pane toggles (the template check on the duplicate msgids is closed by TASK-23), and `COMPACT_BREAKPOINT_SP` and `DESK_LABEL_MARGIN` are each defined exactly once under src/. Smoke `smoke/alignment/rename.rs` (asserts only): caret in chapter 1, row menu opened on row 3, Rename chosen -> popover for chapter 3 with the title selected; Return writes the new title to chapter 3's manifest entry only (chapters 1 and 2 byte-identical, read back through the core); Esc leaves `book.toml` byte-identical; an empty title is saved as the untitled title by `validate_title`; a control character (injected through the popover entry) keeps the popover open with the error text and `book.toml` unchanged; the row menu holds Rename, then Move Up and Move Down, one separator. Fails before.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] The label of an action is identical in the main menu, the row menu, the add row and the shortcuts window (read in the smoke tree)
- [ ] Plain and fixture smoke stdout unchanged
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: bible §6.3 (labels, Row menu), mockups 06 and 08, NAT-04 (Esc returns the caret).

---

### TASK-22 — Keyboard smoke steps: Rename, Preferences, view switching, accessible names

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-12, TASK-13, TASK-20, TASK-21
**Spec refs**: FR-05, FR-23, FR-27, FR-34, FR-35, NFR-01, NFR-09 (EC-23, OQ-22, OQ-24d)
**Files in scope**: tests/keyboard_smoke.py; src/ui/smoke/keyboard.rs
**Agent**: test-writer-fixer
**Tech context**: xdotool keyboard smoke, widget-tree dump with accessible names

**Description**:
Add keyboard steps for every action this milestone adds, each reachable without a pointer: Rename (Shift+F10 on a focused row, then Return: at most 2 key presses after the menu opens, new title typed, Return commits, caret back on the page; Esc leaves the title), `win.preferences` (Ctrl+, stays quiet in the plain build and opens, then Esc closes with `focus editor` reported, in the fixture build), `win.show-view` (fixture: Ctrl+2 shows the fixture view, Ctrl+1 returns; Ctrl+1 stays quiet in the plain build), F6 visiting a focusable MARGIN section row in the fixture build, and the `menu` line listing the fixture entry with no change to any literal. Set `EXTRA_ACTIONS = ("win.show-view",)` in the same commit as the `ACTIONS` edit (OQ-22). The smoke tree dump reports accessible names and fails naming the widget type for a new control without one (switcher buttons, switch rows, row-menu items, Preferences close button).

**Test to write first** (TDD):
```
Python unit tests: `ACTIONS` equals `sorted(table) + EXTRA_ACTIONS`; a static test fails when `win.preferences`, `win.show-view` or `win.rename-chapter` is not named in a `*_steps` function; an action added to `ACTIONS` with no key path makes the run fail naming it (checked once with a deliberate fake, then removed). End-to-end: `xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py` in the plain and the fixture builds passes; the Rename step asserts `book.toml` holds the typed title after Return and the old one after Esc. Fails before (steps absent).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] Keyboard smoke passes in both builds; 100 % of new actions have a step (NFR-01)
- [ ] 0 new controls without an accessible name in the tree dump

---

### TASK-23 — Italian catalog and template for every 6A string

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-17, TASK-18, TASK-19, TASK-20, TASK-21
**Spec refs**: FR-25, NFR-02 (HD-12, OQ-04)
**Files in scope**: po/stesura.pot; po/it.po; src/ui/smoke/locale_check.rs
**Agent**: en-it-software-translator
**Tech context**: gettext .po/.pot, Italian title style, tests/test_catalogs.py gate, locale smoke

**Description**:
Regenerate `po/stesura.pot` with `sh po/update-pot.sh` (never hand-merge) and translate each new or changed msgid in Italian title style per OQ-04 using the italian-localization-conventions and software-string-handling guidance: Rename, New Chapter, Move Up, Move Down, Split Chapter, Merge With Previous Chapter, Delete Chapter, Strikethrough, Flush Paragraph, Poetry, Body Paragraph, Preferences, Optional Features, Page, the view title Manuscript if new, the single pane-toggle tooltip, and the header-capitalised labels of the BOOK pane add row; no fuzzy entry; placeholders and mnemonics as the gate requires. Extend `locale_check.rs` so each changed label and each Features-page string of the fixture descriptor resolves to a non-empty Italian msgstr different from the msgid. Catalog sync is a wave-boundary gate (section 5 rule 8): this task closes it.

**Test to write first** (TDD):
```
First extend `locale_check.rs` and run `LANGUAGE=it LANG=it_IT.UTF-8 xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke --expect-locale it` (needs the .mo files built as in CI): it fails naming a missing msgstr; then `python3 tests/test_catalogs.py` fails as out of date; after regeneration and translation both pass, and `it.po` has no msgid absent from the template and no fuzzy entry.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] `python3 tests/test_catalogs.py` passes (template fresh, completeness, no fuzzy, no hardcoded string)
- [ ] Italian smoke with `--expect-locale it` passes; "Move chapter up" style divergence between menus is gone

---

### TASK-24 — Preferences robustness scenarios: failures, unknown ids, rapid toggles, module off while shown

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: yes
**Depends on**: TASK-20
**Spec refs**: FR-06, FR-19, FR-20, FR-21, NFR-05, NFR-06 (EC-08, EC-09, EC-12, EC-13, EC-15)
**Files in scope**: src/ui/smoke/preferences/robust.rs; src/ui/smoke/preferences.rs (call line only)
**Agent**: test-writer-fixer
**Tech context**: GTK smoke scenarios over the Features page, G_DEBUG=fatal-criticals, read-only directory handling

**Description**:
Test-only task completing the Preferences evidence of spec 7.2 on the final wiring: save failure by external change (switch returns to its stored position, handler counter 1, toast text path-free, no action or host change, external bytes kept, a second flip after the page is rebuilt succeeds), save failure on a read-only library directory (mode 0555; reported as skipped, not passed, when the effective user is root), a second `Library` handle writing first (two-process case: the refused toggle refreshes switches and actions to the disk state), 100 alternating toggles keeping `zz-unknown` and `zz-other` intact, 20 rapid flips under `G_DEBUG=fatal-criticals` (each action once, state equals last position), opening and closing Preferences writes nothing (bytes and mtime), and module-off while the fixture view is shown with a 5-character selection, a scroll offset and the main-menu popover open on the fixture entry (Manuscript shown, caret, selection and scroll equal, text view focused, popover keeps open without the entry). A defect found is fixed after a section 6 entry in the owning file.

**Test to write first** (TDD):
```
Each scenario above is the test and is authored first; its assertion is the listed outcome (for example, after the external write and one flip: `switch.is_active()` equals the stored value, `handler_count == 1`, `describe()` equals the prior report). Expected before: scenarios exist but are unexecuted; any failing one exposes a real defect.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] All scenarios pass in the fixture smoke; the skipped root case is reported as skipped
- [ ] Plain smoke stdout unchanged

---

### TASK-25 — First recorded mockup check, deviation fixes and 6A checkpoint

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-24
**Parallel**: no
**Depends on**: TASK-22, TASK-23, TASK-24
**Spec refs**: FR-38, FR-39, FR-40, NFR-08 (G-08, spec 5.4)
**Files in scope**: DEVELOPMENT.md (6A checkpoint); tests/test_documentation.py (validator); tests/mockup_capture.py (new, optional capture script); docs/plans and docs/specs only for status lines; src/ui/** only for a composition deviation found by the check (each logged in section 6 before the edit)
**Agent**: gnome-app-developer
**Tech context**: Xvfb capture of a real run, mockup comparison, DEVELOPMENT.md checkpoint

**Description**:
Per AGENTS.md section 1 and spec 5.4: build the candidate and capture each delivered screen from a real run at the mockup's size and state: 1440 x 900 for 01 (panes open), 02 (dimmed 1.5 s after typing), 03 (panes closed), 08 (row menu open), 09 (Go to, Ctrl+L), 12 (main menu), 21 (Features page, fixture build only; otherwise recorded not made), 23 (shortcuts window), 24 (toast with Undo after a move), 25 (save-error banner), 26 (irreversible-action alert, delete chapter), and 400 x 860 for 27 and 28 (narrow, narrow with BOOK overlay). Means: the smoke run under `xvfb-run -a dbus-run-session` with a capture step or `tests/mockup_capture.py`; real GNOME is not made unless the owner runs it (OQ-15, OQ-27). Compare composition only (regions and order, controls, labels and capitalisation, menu items and grouping, pane sections, states), not pixels or sample text. Record exactly 13 rows in a `DEVELOPMENT.md` checkpoint, one result each: matches, deviation fixed, `CANON GAP` with its decision, not delivered yet (with its phase: 01 Notes tab and MARGIN sections M7, today count M14; 08 Page Kind… M13, Export Chapter… M15, Move to Darlings M7; 12 and 21 deviations OQ-09, OQ-10, OQ-18), or not made with a reason, plus the means of capture. Fix or log every composition deviation; a comparison not made is recorded as not made. Also record the NFR-03 complexity as unmeasured when no tool exists, the p95 measurements of NFR-04 and NFR-05 from stderr, the quoted golden diffs, and the local gate results. Flatpak cannot be built on this host; the Flatpak workflow runs in CI only, on the exact SHA, with the owner's authorization.

**Test to write first** (TDD):
```
First, in tests/test_documentation.py add the checkpoint validator (runs once the 6A heading exists): 13 mockups (01, 02, 03, 08, 09, 12, 21, 23, 24, 25, 26, 27, 28), exactly one result each, means of capture stated; fixture checkpoints with 12 rows, a row with two results, a "matches" row with no means, a "not delivered yet" row with no phase, or a "CANON GAP" row with no decision each fail naming the mockup number. And the pure capture-dimension function: a PNG header 1440 x 900 is accepted for 01 to 26 and 400 x 860 for 27 and 28; 1440 x 899 or the wrong pair for 27 is rejected; a missing file is "not made", never a pass. Both fail before the checkpoint exists, then pass on the recorded one.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests (`cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`)
- [ ] 13 rows recorded, validator and capture-dimension tests pass, no pixel or sample-text difference listed as a deviation
- [ ] Local gates run and recorded: cargo test (core, workspace no-default-features and all-features), clippy, fmt, English, fixture, Italian and keyboard smokes, test_catalogs, test_packaging, test_flatpak, test_features, test_shell_hosts; any gate not run is recorded as not run
- [ ] Candidate-SHA CI results are recorded only after they are observed
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Anchors: every screen of the 13 mockups, bible §6.1 to §6.9; no element a later milestone delivers is faked or disabled.

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list.
7. Allowed overlap: one-line module declarations or runner calls in `src/ui.rs` and `src/ui/smoke.rs` may be added by any task that creates a module; when two tasks of one wave both add one, the later merge keeps both lines. Every other file belongs to one task per wave. Parallel tasks of a wave run in separate git worktrees (or the build serialises their `cargo` runs), because all agents of one tree share one Cargo target and a red phase breaks the build for the others.
8. Catalog sync is a wave-boundary gate: `po/` and the Italian catalog are edited only by TASK-23. Between TASK-02 and TASK-23, `python3 tests/test_catalogs.py` template-freshness and completeness checks are expected out of date for new msgids; tasks keep the hardcoded-string scan clean (every user string a `gettext` literal) and must not edit `po/`. TASK-23 closes the gate and no wave-9 task starts before it passes.
9. Shared test files are edited by one task per wave: `tests/test_shell_hosts.py` (TASKS 01, 10, 15, 21), `tests/keyboard_smoke.py` (TASKS 13, 22), the golden files (TASKS 15, 20, one hand-reviewed diff each), `src/ui/smoke/hosts/*` and `src/ui/smoke/preferences/*` (one file per task, stubs created by TASKS 02 and 03).
10. Lane order is binding: TASKS 18 and 20 (B wiring) and TASKS 19 and 21 (C) do not start before TASK-15 (end of lane A). The split of `ProjectPage::new` (TASK-01) lands before any host is wired.
11. Gates run in CI on the exact candidate SHA; a gate that did not run is "not run". GTK smokes need `xvfb-run -a dbus-run-session`; they do not establish real GNOME Wayland or Orca behaviour. The Flatpak is built only by the CI workflow (never locally), after the owner authorizes pushing and dispatching. Implementers do not commit, push or open pull requests unless the orchestrator instructs it.
12. A host source file is never edited to accommodate a module, and no host file names a feature id (FR-33).

---

## 6. Plan Changes

<!-- Append-only log. One line per change, structured format.
     If this SP derives from a LP, deviations that affect downstream
     milestones must be flagged with [LP-IMPACT] for propagation. -->

- 2026-12-24 | plan | added | Smoke scenarios live in submodule directories (`src/ui/smoke/hosts/`, `smoke/preferences/`, `smoke/alignment/`) with runners `smoke/hosts.rs`, `smoke/preferences.rs`, `smoke/alignment.rs`, so parallel tasks never edit one file; spec 4.5 names `smoke/hosts.rs` and `smoke/preferences.rs` as files and does not forbid submodules (as `edit_bridge/` exists)
- 2026-12-24 | TASK-10, TASK-11 | changed | Format/Chapter registration stays in `book_shell.rs` (TASK-10) and the row-menu `order` group is registered by `BookPane` itself (TASK-11), so the menus keep their content at every wave; spec 4.3 describes registration from `BookShell::install` for both; TASK-12 keeps the join in `BookShell`
- 2026-12-24 | TASK-12 | changed | F6 and MARGIN: keep the MARGIN root as an F6 region while the pane is open [ASSUMED]; spec 7.3 FR-10 row ("never lands on an empty MARGIN") contradicts 7.2 and the keyboard-smoke region list; owner may reverse
- 2026-12-24 | TASK-23 | added | Catalog sync is a wave-boundary gate (section 5 rule 8) because each task has one agent and the Italian translation belongs to `en-it-software-translator`; `po/` is a shared file merged one lane at a time (spec 4.5)
- 2026-12-24 | TASK-15, TASK-24 | added | Two test-only tasks by `test-writer-fixer` on code that already exists (red phase is a scenario that exposes a defect); a defect is fixed in its owning lane file only after a section 6 entry
- 2026-12-24 | all | added | No task uses `general-purpose`; the roster (`gnome-app-developer`, `rust-engineer`, `test-writer-fixer`, `en-it-software-translator`) covers every domain; no roster gap; no help-update wave (spec §6.3 absent)
