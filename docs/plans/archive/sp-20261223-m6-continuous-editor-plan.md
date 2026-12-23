> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] Milestone 6: Continuous editor and owner check 1

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 6
```

**Date**: 2026-12-23
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-23
**Spec ref**: `docs/specs/sp-20261223-m6-continuous-editor-spec.md`

---

## 1. Context

This plan implements Milestone 6 of `docs/plans/lp-20261217-stesura-1-0-plan.md` (parent FR-12, FR-14 to FR-21, FR-30; MC-01 to MC-03): the whole book becomes one continuous editable `GtkTextView` surface bound to the M5 `EditingSession` (M3 verdict: `GtkTextView` kept), with chapter sheets, chapter heads outside the buffer, Enter gestures, core formatting, the project window with BOOK and MARGIN panes, a save-failure banner driven by `FlushState`, an isolated test library and a release-profile test bundle with install steps. Code work happens in the worktree `/home/stesura-dev/stesura-m6` (branch `feature/m6-continuous-editor`, from main 22d4aa8); every path in this plan is relative to that worktree root. The requirements, decisions (M6D-01 to M6D-24), contracts and test ids (U-, I-, EC-, MC-) are in the spec and are not repeated here; the code assessment is `docs/specs/sp-20261223-m6-continuous-editor-assessment/consolidated-inputs.md`. The owner authorized the push and a draft pull request only: no merge and no manual Flatpak dispatch are planned. **MC-03 owner check 1 is NOT performed by this plan**: the checklist is delivered and the check stays open for the owner; no task claims IBus, Orca or Wayland results. The UI canon `docs/canon/ui-design-bible.md` is present, so UI-touching tasks carry the compliance criterion. The spec has no section 6.2 (Spec Impact) and no section 6.3 (Help Impact), so no help-update wave is generated; there is no `help-root` convention in this repository.

**Parallelism design.** Wave 1 creates the skeleton (every new file as an empty module plus its `mod` line), so later parallel tasks own whole files and never edit a registration line. Contract-first order: core APIs (SpanMap, layout, user actions, request_flush) and pure UI modules come before the GTK modules that consume them; `BookEditor` (TASK-33) is the single composition point, and the action and bridge modules follow it. Tech debt goes first: the smoke that pins the old one-chapter refusal (TASK-03), the packaging contract tests (TASK-02) and the missing root-crate test floor (TASK-18). Tasks of one wave share one worktree and one Cargo target directory; see the compile rule in section 5.

> ⚠️ **Spec gaps** (flagged, not invented; none blocks a task):
> - Spec FR-03 names `replace_projected` but M6D-04 decides `replace` (O(book) per keystroke otherwise); tasks follow M6D-04 and the outcome of FR-03 (one typing edit per key, core coalescing) is kept.
> - OQ-M6-QA-02: golden lines for scenarios S8 to S10 are only proposed; TASK-40 implements them as [ASSUMED] golden lines.
> - OQ-M6-23: the final root-crate test floor is unknown until the tests exist; TASK-18 sets it to the count observed now and TASK-46 raises it to the observed final count.
> - The accelerator for New chapter (Shift+Ctrl+N) is [ASSUMED] and clash-tested (TASK-13, TASK-36).
> - No FR is already satisfied without code; parent FR-12 and FR-14 to FR-21 are covered through FR-01 to FR-82 of the spec.

---

## 2. Dependency Graph

```mermaid
graph TD
    T01["TASK-01"]
    T02["TASK-02"]
    T03["TASK-03"]
    T04["TASK-04"]
    T05["TASK-05"]
    T06["TASK-06"]
    T07["TASK-07"]
    T08["TASK-08"]
    T09["TASK-09"]
    T10["TASK-10"]
    T11["TASK-11"]
    T12["TASK-12"]
    T13["TASK-13"]
    T14["TASK-14"]
    T15["TASK-15"]
    T16["TASK-16"]
    T17["TASK-17"]
    T18["TASK-18"]
    T19["TASK-19"]
    T20["TASK-20"]
    T21["TASK-21"]
    T22["TASK-22"]
    T23["TASK-23"]
    T24["TASK-24"]
    T25["TASK-25"]
    T26["TASK-26"]
    T27["TASK-27"]
    T28["TASK-28"]
    T29["TASK-29"]
    T30["TASK-30"]
    T31["TASK-31"]
    T32["TASK-32"]
    T33["TASK-33"]
    T34["TASK-34"]
    T35["TASK-35"]
    T36["TASK-36"]
    T37["TASK-37"]
    T38["TASK-38"]
    T39["TASK-39"]
    T40["TASK-40"]
    T41["TASK-41"]
    T42["TASK-42"]
    T43["TASK-43"]
    T44["TASK-44"]
    T45["TASK-45"]
    T46["TASK-46"]
    T47["TASK-47"]
    T48["TASK-48"]
    T49["TASK-49"]
    T50["TASK-50"]
    T51["TASK-51"]
    T52["TASK-52"]
    T53["TASK-53"]
    T01 --> T05
    T01 --> T06
    T01 --> T07
    T01 --> T08
    T01 --> T09
    T01 --> T10
    T01 --> T11
    T01 --> T12
    T01 --> T13
    T01 --> T14
    T01 --> T15
    T01 --> T16
    T01 --> T17
    T02 --> T18
    T01 --> T19
    T06 --> T19
    T01 --> T20
    T06 --> T20
    T05 --> T21
    T06 --> T21
    T06 --> T22
    T10 --> T22
    T12 --> T23
    T08 --> T24
    T12 --> T24
    T10 --> T25
    T10 --> T26
    T10 --> T27
    T11 --> T27
    T13 --> T28
    T06 --> T29
    T21 --> T29
    T22 --> T29
    T05 --> T30
    T06 --> T30
    T21 --> T30
    T22 --> T30
    T10 --> T31
    T27 --> T31
    T23 --> T32
    T25 --> T32
    T26 --> T32
    T27 --> T32
    T05 --> T33
    T07 --> T33
    T08 --> T33
    T21 --> T33
    T23 --> T33
    T24 --> T33
    T29 --> T33
    T30 --> T33
    T31 --> T33
    T32 --> T33
    T07 --> T34
    T14 --> T34
    T33 --> T34
    T13 --> T35
    T19 --> T35
    T33 --> T35
    T13 --> T36
    T26 --> T36
    T33 --> T36
    T13 --> T37
    T16 --> T37
    T17 --> T37
    T25 --> T37
    T28 --> T37
    T33 --> T37
    T09 --> T38
    T20 --> T38
    T33 --> T38
    T15 --> T39
    T24 --> T39
    T28 --> T39
    T34 --> T39
    T35 --> T39
    T36 --> T39
    T37 --> T39
    T38 --> T39
    T39 --> T40
    T39 --> T41
    T13 --> T42
    T39 --> T42
    T04 --> T43
    T39 --> T43
    T02 --> T44
    T04 --> T44
    T39 --> T44
    T39 --> T45
    T18 --> T46
    T40 --> T46
    T41 --> T46
    T42 --> T46
    T44 --> T46
    T40 --> T47
    T41 --> T47
    T42 --> T47
    T02 --> T48
    T04 --> T48
    T43 --> T48
    T45 --> T49
    T46 --> T49
    T47 --> T49
    T48 --> T49
    T49 --> T50
    T44 --> T51
    T45 --> T51
    T48 --> T51
    T50 --> T51
    T51 --> T52
    T52 --> T53
```

---

## 3. Execution Waves

### Wave 1 — Skeleton, packaging, smoke debt and fixture generator

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-01 | Skeleton: module lines and empty files for parallel scopes | ✓ | — |
| TASK-02 | Release profile, release Flatpak build and pinned contract tests | ✓ | — |
| TASK-03 | Remove the single-chapter refusal smoke and register the new smoke modules | ✓ | — |
| TASK-04 | Deterministic long-book fixture generator (core example) | ✓ | — |

### Wave 2 — Core leaf modules, pure UI modules and CI floor

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-05 | Core SpanMap: chapter spans, apply and structural diff | ✓ | TASK-01 |
| TASK-06 | Core ChapterLayout, chapter_len and count_words | ✓ | TASK-01 |
| TASK-07 | Core user actions: begin/end fold and history mark | ✓ | TASK-01 |
| TASK-08 | Core request_flush and stale dead_code allows in session modules | ✓ | TASK-01 |
| TASK-09 | Enter gesture state machine (pure) | ✓ | TASK-01 |
| TASK-10 | PageTheme and the single .page-surface stylesheet | ✓ | TASK-01 |
| TASK-11 | Lift sheet_geometry from the chapter-sheets spike | ✓ | TASK-01 |
| TASK-12 | failure_text: variant-only wording for session outcomes | ✓ | TASK-01 |
| TASK-13 | accelerators.rs: one shortcut table and clash validation | ✓ | TASK-01 |
| TASK-14 | edit_bridge decision table and paste sanitising (pure) | ✓ | TASK-01 |
| TASK-15 | --library-dir validation and launch options (pure) | ✓ | TASK-01 |
| TASK-16 | caret_memory: caret, selection and scroll snapshot and restore | ✓ | TASK-01 |
| TASK-17 | Go to popover and title matching | ✓ | TASK-01 |
| TASK-18 | CI floor for the root crate and keyboard-script unit tests | ✓ | TASK-02 |

### Wave 3 — Core formatting, registry, tags, save path, chrome and page view

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-19 | Core formatting: toggle marks and set block look | ✓ | TASK-01, TASK-06 |
| TASK-20 | Core scene break, stanza end and chapter from scene break | ✓ | TASK-01, TASK-06 |
| TASK-21 | ChapterRegistry: SpanMap plus per-chapter view state | ✓ | TASK-05, TASK-06 |
| TASK-22 | format_tags: GtkTextTag mapping from ChapterLayout | ✓ | TASK-06, TASK-10 |
| TASK-23 | save_banner: BannerModel and AdwBanner presenter | ✓ | TASK-12 |
| TASK-24 | flush_pump and close_guard | ✓ | TASK-08, TASK-12 |
| TASK-25 | corner_status and chrome_dimming | ✓ | TASK-10 |
| TASK-26 | BOOK and MARGIN panes | ✓ | TASK-10 |
| TASK-27 | ManuscriptView: GtkTextView subclass with sheets below text | ✓ | TASK-10, TASK-11 |
| TASK-28 | AdwShortcutsDialog built from the shortcut table | ✓ | TASK-13 |

### Wave 4 — Buffer rendering, chapter heads and project window

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-29 | buffer_render: fill and retag under the applying guard | ✓ | TASK-06, TASK-21, TASK-22 |
| TASK-30 | buffer_render apply: report patching, structural diff, caret and reveal | ✓ | TASK-05, TASK-06, TASK-21, TASK-22 |
| TASK-31 | Chapter heads, heading role and Rename popover | ✓ | TASK-10, TASK-27 |
| TASK-32 | Project window composition: header, split views, banner overlay | ✓ | TASK-23, TASK-25, TASK-26, TASK-27 |

### Wave 5 — BookEditor owner

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-33 | BookEditor: per-book owner of session, registry and guard | — | TASK-05, TASK-07, TASK-08, TASK-21, TASK-23, TASK-24, TASK-29, TASK-30, TASK-31, TASK-32 |

### Wave 6 — Edit bridge and action modules

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-34 | edit_bridge wiring: buffer signals to session calls | ✓ | TASK-07, TASK-14, TASK-33 |
| TASK-35 | edit_actions: Undo, Redo, marks, flush and poetry | ✓ | TASK-13, TASK-19, TASK-33 |
| TASK-36 | chapter_actions: rename, new, move, split, merge and delete with toast | ✓ | TASK-13, TASK-26, TASK-33 |
| TASK-37 | navigation_actions: panes, regions, chapter jumps, zoom, Go to, dimming wiring | ✓ | TASK-13, TASK-16, TASK-17, TASK-25, TASK-28, TASK-33 |
| TASK-38 | enter_controller: Enter key controller feeding the gesture | ✓ | TASK-09, TASK-20, TASK-33 |

### Wave 7 — Integration and removal of the old editor

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-39 | Integration: Workspace on BookEditor, library view, main.rs, removal of the old editor | — | TASK-15, TASK-24, TASK-28, TASK-34, TASK-35, TASK-36, TASK-37, TASK-38 |

### Wave 8 — Smokes, measurement harness and documentation

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-40 | Smoke: continuous-editor input path, structure, formatting, chrome, library | ✓ | TASK-39 |
| TASK-41 | Smoke: save failure, banner, retry, reconcile, guarded close | ✓ | TASK-39 |
| TASK-42 | Keyboard smoke: every action by keyboard alone | ✓ | TASK-13, TASK-39 |
| TASK-43 | Measurement harness --measure-editor and core edit-path cost tests | ✓ | TASK-04, TASK-39 |
| TASK-44 | Docs: install steps, owner check 1 checklist, README and documentation contract test | ✓ | TASK-02, TASK-04, TASK-39 |
| TASK-45 | Canon: record gaps and decisions in the UI design bible | ✓ | TASK-39 |

### Wave 9 — CI gates, catalogs with golden files, measurements

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-46 | CI gates: release-profile smoke, raised floors, fixture artifact, documentation test | ✓ | TASK-18, TASK-40, TASK-41, TASK-42, TASK-44 |
| TASK-47 | Catalogs, Italian translations and golden files | ✓ | TASK-40, TASK-41, TASK-42 |
| TASK-48 | Run the measurements on the release profile and record them | ✓ | TASK-02, TASK-04, TASK-43 |

### Wave 10 — Local gates A (Rust)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-49 | Local gates A: Rust formatting, lints and workspace tests | — | TASK-45, TASK-46, TASK-47, TASK-48 |

### Wave 11 — Local gates B (smokes and contract tests)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-50 | Local gates B: smokes, keyboard smoke, Italian smoke, Python contract tests | — | TASK-49 |

### Wave 12 — DEVELOPMENT.md checkpoint

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-51 | DEVELOPMENT.md M6 checkpoint (observed results only) | — | TASK-44, TASK-45, TASK-48, TASK-50 |

### Wave 13 — Push and draft pull request

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-52 | Push the branch and open the draft pull request | — | TASK-51 |

### Wave 14 — Bounded CI watch

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-53 | Single bounded foreground CI watch on the exact SHA | — | TASK-52 |

---

## 4. Tasks

### TASK-01 — Skeleton: module lines and empty files for parallel scopes

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: NFR-10
**Files in scope**:
- crates/stesura-core/src/editing_session.rs (mod lines only)
- crates/stesura-core/src/manuscript.rs (mod lines only)
- crates/stesura-core/src/document.rs (mod lines only)
- crates/stesura-core/src/document/edit.rs (visibility of flatten/rebuild items to pub(super) only)
- crates/stesura-core/src/editing_session/{span_map,user_action,formatting,scene_commands}.rs (new, doc comment only)
- crates/stesura-core/src/manuscript/{layout,words}.rs and crates/stesura-core/src/document/{format,scene}.rs (new, doc comment only)
- src/ui.rs (mod lines only)
- src/ui/{book_editor,chapter_registry,buffer_render,format_tags,edit_bridge,enter_gesture,enter_controller,manuscript_view,sheet_geometry,chapter_heads,rename_popover,page_theme,project_window,book_pane,margin_pane,corner_status,chrome_dimming,caret_memory,edit_actions,chapter_actions,navigation_actions,go_to,accelerators,shortcuts_dialog,flush_pump,save_banner,close_guard,failure_text,library_dir}.rs (new, doc comment only)
- src/ui/buffer_render/apply.rs and src/ui/edit_bridge/decision.rs (new, doc comment only; the parent files declare them with `mod`)
- src/ui/measure.rs (new, #[cfg(feature = "fixture")] declaration in src/ui.rs; stub `pub(super) fn run(fixture: &Path, report: &Path) -> std::process::ExitCode`)
**Agent**: rust-engineer
**Tech context**: Rust module tree, mod declarations only

**Description**:
Creates every new source file named in spec 4.1 as an empty module (a `//!` doc comment) and registers it with its `mod` line, so that every later task owns whole files and no two parallel tasks edit a registration line. Also widens the visibility of the flatten and rebuild items of `document/edit.rs` to `pub(super)` so `document/format.rs` and `document/scene.rs` can reuse them. No behaviour, no `pub use` of items that do not exist yet. Out of scope: removing `editor_view.rs`, `projected_action.rs` or moving `SHELL_ACCELERATORS` (task 39). The smoke module registrations belong to TASK-03.

**Test to write first** (TDD):
```
Compile-level check only (module registration has no runtime behaviour): `cargo build --locked --workspace` succeeds with 0 new warnings and `cargo test --locked -p stesura-core` still reports at least 873 passed, 0 ignored. Also a one-line assertion script: `git diff --stat` lists only the files above and every new file is at most 3 lines.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo build --locked --workspace` and `cargo test --locked -p stesura-core --no-compile` equivalent (`cargo test --locked -p stesura-core`) pass unchanged
- [ ] No new file contains an item other than a `//!` doc comment (the measure stub and `mod` lines excepted)

---

### TASK-02 — Release profile, release Flatpak build and pinned contract tests

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-76, NFR-11
**Files in scope**:
- Cargo.toml (workspace [profile.release] only)
- flatpak/io.github.paolo_santucci.Stesura.json
- tests/test_flatpak.py
- tests/test_packaging.py (manifest gates only)
- data/install.sh (only if the source path argument needs it)
**Agent**: infra-ops
**Tech context**: Cargo profile, Flatpak manifest build-commands, Python contract tests with mutation tests

**Description**:
Adds an explicit `[profile.release]` (`opt-level = 3`, `debug = false`, `lto = "thin"`, `codegen-units = 1`, `panic = "unwind"`, M6D-23), changes the Flatpak build-commands to `cargo build --frozen --release` and `sh data/install.sh target/release/stesura /app`, and updates the pinned strings in `tests/test_flatpak.py` and the manifest gates in `tests/test_packaging.py` in the same commit, each with a mutation test. Flatpak permissions stay unchanged and no `--features` appears in the shipped build. No workflow dispatch (not authorized).

**Test to write first** (TDD):
```
In tests/test_flatpak.py: given the manifest with build-commands `cargo build --frozen` (debug) the test fails with the message naming the missing `--release`; given the new manifest it passes. Mutation tests: removing `--frozen`, adding `--features fixture`, and changing the install path back to `target/debug` each make the contract test fail. In tests/test_packaging.py: a Cargo.toml without `[profile.release]` or with `debug = true` fails.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `python3 tests/test_flatpak.py` and `python3 tests/test_packaging.py` pass
- [ ] Each of the three mutations listed is rejected by a test
- [ ] `flatpak/*.json` finish-args unchanged (diff shows only build-commands)
- [ ] The Flatpak build is not run locally and not dispatched

---

### TASK-03 — Remove the single-chapter refusal smoke and register the new smoke modules

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-75, FR-78
**Files in scope**:
- src/ui/smoke.rs
- src/ui/smoke/failure.rs
- src/ui/smoke/continuous_editor.rs (new, stub run fn)
- src/ui/smoke/save_failure.rs (new, stub run fn)
- tests/golden/smoke-en.txt
- tests/golden/smoke-en-fixture.txt
**Agent**: test-writer-fixer
**Tech context**: Rust GTK smoke harness, golden file

**Description**:
Tech debt first: the scenario `refuses_two_chapters` pins the old `MultiChapterUnsupported` behaviour and would fail the whole `--smoke` run once the editor supports many chapters. Removes that scenario, its golden line (if any) and its call, and registers `mod continuous_editor; mod save_failure;` with stub `pub(super) fn run_all()` functions called from `smoke.rs` in the order of spec 5.1.12, so TASK-40 and TASK-41 fill bodies without touching `smoke.rs`. The msgid of the one-chapter message stays until TASK-47 because `error_text` still maps the variant. Out of scope: any new scenario body.

**Test to write first** (TDD):
```
Before: `--smoke` output contains the refusal scenario line. After: run `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` and diff stdout with `tests/golden/smoke-en.txt`: no line mentions two chapters, the remaining golden lines are byte-identical, the stub run_all functions print nothing. Expected failing step first: the golden file still holds the removed line, so the diff fails until the line is deleted.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Smoke output equals the edited golden file for the default and `--features fixture` runs
- [ ] `grep -rn "refuses_two_chapters" src tests` returns nothing
- [ ] The stub `run_all` functions compile with no `dead_code` allow (they are called from `smoke.rs`)

---

### TASK-04 — Deterministic long-book fixture generator (core example)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-74, NFR-01
**Files in scope**:
- crates/stesura-core/examples/long_book.rs
- crates/stesura-core/Cargo.toml ([[example]] entry only)
- crates/stesura-core/tests/ or a core test module file for the generator test (new file under crates/stesura-core/src/testing/ only if the testing module is the existing home)
**Agent**: rust-engineer
**Tech context**: Rust example binary using the public Library API, deterministic PRNG

**Description**:
Writes the 150,000-word, 100-chapter library through `Library` only: fixed seed `0x5EED_0006`, a title on each chapter except one untitled, an empty middle chapter, an empty last chapter, Unicode text (`È🌱`, `漢é`), usage `cargo run -p stesura-core --example long_book -- DIR` with a create-only DIR (must not exist, parent must exist). Never part of the shipped binary. The generator hash is stable between runs.

**Test to write first** (TDD):
```
Run the generator twice into two new directories; open each through `Library`: 100 chapters, word count 150,000 within 1 % using `count_words`-equivalent whitespace split, the middle and the last chapter are empty, one chapter has no title, text contains `È🌱` and `漢é`. The two directory trees have identical content hashes. Error: DIR that already exists returns exit code 1 with a usage line and writes nothing.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] I-11 style test passes: `cargo test --locked -p stesura-core long_book`
- [ ] Existing DIR is refused with nothing written
- [ ] `cargo build --locked --workspace` leaves no example in the application binary

---

### TASK-05 — Core SpanMap: chapter spans, apply and structural diff

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-13, FR-12, FR-05, FR-37
**Files in scope**:
- crates/stesura-core/src/editing_session/span_map.rs
- crates/stesura-core/src/editing_session.rs (single `pub use` line for SpanMap, SpanStep)
**Agent**: rust-engineer
**Tech context**: Rust data structure over Manuscript and ChangeReport, Unicode scalar offsets

**Description**:
Implements `SpanMap` per spec 5.1.1: `from_manuscript`, `len`, `chapters`, `span`, `position` (same tie-break as `Projection::position`), `offset`, `apply` (text reports) and `diff` (structural reports) in O(log chapters) per conversion, keyed by chapter UUID, no GTK type. Errors leave the map unchanged. Includes a model test against `Projection` driven by a session. Out of scope: the view state per chapter (TASK-21).

**Test to write first** (TDD):
```
Given a manuscript of three chapters with the middle empty and text `È🌱`: `from_manuscript(m).len() == m.project().text.chars().count()`; for every offset 0..=len `position(offset) == Projection::position(offset)`; `offset(position(o)) == o`; `position(len+1)` returns `Error::InvalidLocation`. After a delete crossing two chapters `apply(&report)` equals `from_manuscript(after)`. A report with `structure_changed == true` returns `InvalidStructuralEdit` and the map equals its pre-call clone; `diff` after a Reorder returns Remove/Insert steps whose application equals `from_manuscript(after)`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-01 to U-09 pass: `cargo test --locked -p stesura-core editing_session::span_map`
- [ ] Failure paths leave the map equal to a clone taken before the call
- [ ] No `Ref`, no GTK import, rustdoc with `# Errors`

---

### TASK-06 — Core ChapterLayout, chapter_len and count_words

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-23, FR-24, FR-28, FR-43, FR-47, FR-53
**Files in scope**:
- crates/stesura-core/src/manuscript/layout.rs
- crates/stesura-core/src/manuscript/words.rs
- crates/stesura-core/src/manuscript.rs (pub use lines only)
**Agent**: rust-engineer
**Tech context**: Rust read model over the M4 document model; Unicode word rules (parent OQ-20)

**Description**:
Implements `Manuscript::chapter_layout`, `Manuscript::chapter_len`, the layout types (`ChapterLayout`, `BlockLayout`, `BlockKind`, `MarkRun`, `MarkSet`, `InlineAtom`) and `count_words` per spec 5.1.2, re-exporting `Mark` and `ParagraphStyle`. `opens_section` is true for the first text block of a chapter and the first text block after a scene break; a stanza is reported per line. O(chapter), no new dependency.

**Test to write first** (TDD):
```
Given a chapter holding a body paragraph, a flush paragraph, a two-line stanza, a scene break, then a paragraph with a Strong run: `chapter_layout` returns blocks `[Paragraph(Body){opens_section}, Paragraph(Flush), StanzaLine{first,!last}, StanzaLine{!first,last}, SceneBreak, Paragraph(Body){opens_section}]`, `marks` holds one run with {Strong}, `text` equals the projection span. `count_words("l'amico è qui")` is 4 (apostrophe between letters ends a word), `count_words("a￼b")` is 2, `count_words("")` is 0 and `count_words(x)+count_words(y) == count_words(x + " " + y)`. Unknown chapter id returns `InvalidLocation`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-10 to U-15 pass: `cargo test --locked -p stesura-core manuscript::`
- [ ] Layout text equals the projection span for every chapter of a fixture with unknown blocks and atoms

---

### TASK-07 — Core user actions: begin/end fold and history mark

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-04, FR-05, FR-06, FR-09, FR-10, FR-11
**Files in scope**:
- crates/stesura-core/src/editing_session/user_action.rs
- crates/stesura-core/src/editing_session/history.rs
- crates/stesura-core/src/editing_session.rs (mod/pub use line for UserActionEnd only)
**Agent**: rust-engineer
**Tech context**: Rust session history, grouping policy, rollback of recorded edits

**Description**:
Adds `begin_user_action` / `end_user_action(UserActionEnd)` per spec 5.1.3 and the mark-and-fold operation in `history.rs` (M6D-06): two or more edits between the outermost pair become exactly one closed history entry; one edit follows the unchanged grouping policy; `Abandon` reverts the edits recorded since begin and returns the report to replay; a structural call inside closes the action first. Removes the stale `#![allow(dead_code)]` in `history.rs`. Out of scope: GTK wiring.

**Test to write first** (TDD):
```
Given a session with one chapter `abc`: begin; replace(1..2 -> "X"); replace(2..3 -> "Y"); end(Commit) leaves `can_undo`, and one `undo()` restores `abc` (one entry). With a single edit between begin and end, typing coalescing still groups three consecutive typing edits into one Undo. begin; replace; end(Abandon) returns `Some(report)` whose application restores `abc` and leaves `can_redo == false` if nothing was undone before. `end_user_action` without begin returns `InvalidStructuralEdit` and changes nothing. A structural `execute(Rename)` between begin and end closes the fold first. 60 folded actions leave exactly 50 history entries (cap).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-16 to U-23 pass: `cargo test --locked -p stesura-core editing_session::user_action editing_session::history`
- [ ] `grep -n "allow(dead_code)" crates/stesura-core/src/editing_session/history.rs` returns nothing
- [ ] Existing 873-test core floor not lowered

---

### TASK-08 — Core request_flush and stale dead_code allows in session modules

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-15, FR-16, FR-63, FR-67
**Files in scope**:
- crates/stesura-core/src/editing_session/flush_schedule.rs
- crates/stesura-core/src/editing_session/flush_worker.rs
- crates/stesura-core/src/editing_session/change_report.rs
- crates/stesura-core/src/editing_session/grouping.rs
- crates/stesura-core/src/editing_session/clock.rs
**Agent**: rust-engineer
**Tech context**: Rust flush schedule and worker, injected clock

**Description**:
Adds the non-blocking `EditingSession::request_flush(&mut self) -> &FlushState` per spec 5.1.5: makes a pending flush due now and starts it when no job is in flight; never blocks; does nothing for a clean session, a suspended schedule (`ExternalChange`, `Unrecoverable`) or a job in flight, and never retries after those two (M5D-08). Removes the stale `#![allow(dead_code)]` in `change_report.rs`, `grouping.rs`, `clock.rs` and the `cfg_attr` allow in `flush_worker.rs` where the interface now reaches the item.

**Test to write first** (TDD):
```
With the injected clock and a dirty session (one typing edit, deadline 800 ms ahead): `request_flush()` returns `Dirty` or a running state at once without advancing the clock, and a subsequent `poll()` reaches `Clean` with the text on disk. On a clean session `request_flush()` returns `Clean` and starts no job (job counter 0). After a failure classified `ExternalChange`, 10 minutes of injected clock plus repeated `request_flush()` calls start 0 jobs. After a retryable failure (`NothingWritten`), `request_flush()` starts exactly one job.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-35 to U-38 pass: `cargo test --locked -p stesura-core editing_session::`
- [ ] No `allow(dead_code)` remains in the four files unless the item is unreachable from public API (documented inline)

---

### TASK-09 — Enter gesture state machine (pure)

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-38, FR-39, FR-40, FR-41, NFR-08
**Files in scope**:
- src/ui/enter_gesture.rs
**Agent**: rust-engineer
**Tech context**: Pure Rust state machine, no GTK in tested functions

**Description**:
`EnterGesture::press(at, context, now) -> EnterAction` and `reset()` per spec 5.1.8: first press `Newline`, second on the empty paragraph just created `SceneBreak`, third on the position after the break `ChapterFromBreak`; at a stanza line end the first press is `EndStanza`. Any other key, a caret move, an edit from another source, a pause beyond the grouping gap or an active preedit resets the count. Each press is its own Undo step (OQ-M6-07). No GTK item in tested functions.

**Test to write first** (TDD):
```
press(p0, Paragraph{empty:false}, t0) == Newline; press(p1, Paragraph{empty:true}, t0+100ms) == SceneBreak; press(p2, AfterSceneBreak, t0+200ms) == ChapterFromBreak. After `reset()` the next press is Newline. A press at t0+3s (beyond the gap) restarts at Newline. A press with preedit active returns Newline and does not advance the count. StanzaLineEnd first press returns EndStanza; StanzaMidLine returns Newline.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-39 to U-41 pass: `cargo test --locked -p stesura ui::enter_gesture`
- [ ] The test module initialises no GTK

---

### TASK-10 — PageTheme and the single .page-surface stylesheet

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-25, FR-26, FR-27, FR-17, FR-20
**Files in scope**:
- src/ui/page_theme.rs
**Agent**: gnome-app-developer
**Tech context**: GTK CSS provider, libadwaita StyleManager, design tokens

**Description**:
The only file with page colour literals and token values (M6D-18): `PageTheme` values read by the sheet drawing and tags, and a function that produces the `.page-surface` stylesheet text for one display-level `CssProvider`. Paper is the only selectable profile; Night, Light and Brighter values are declared; system high contrast gives sheet `#ffffff`, ink `#000000`, muted ink equal to ink, 1 px ink-colour sheet edge; dark scheme desk rule honoured; a zoom rule in the same provider for 50 %..200 %. Loading is idempotent (one provider, not one per instance). Out of scope: loading it from a window (TASK-27 and TASK-39).

**Test to write first** (TDD):
```
Paper tokens: `PageTheme::paper().page_width == 720`, `pad_x == 72`, `pad_top == 70`, `pad_bottom == 90`; ink/sheet contrast ratio computed from the values is at least 16.3 and muted ink at least 5.5. `stylesheet(&theme)` contains `.page-surface` and every selector scoped under it; high-contrast theme yields `#ffffff`, `#000000`, muted == ink. `zoom_rule(1.5)` differs from `zoom_rule(1.0)`; zoom values below 0.5 or above 2.0 clamp. A scan test over `src/**/*.rs` finds colour literals (`#[0-9a-fA-F]{3,8}`, `rgb(`, `rgba(`) only in `page_theme.rs`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-53 to U-55 pass: `cargo test --locked -p stesura ui::page_theme`
- [ ] Colour-literal scan is part of the test suite and passes (other files may need to be corrected by their owners; list them in the report if the scan finds existing literals outside this task scope)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 4.1 to 4.5 tokens page.*, type.*, chrome.*, motion.*; bible 6.4 Manuscript page.

---

### TASK-11 — Lift sheet_geometry from the chapter-sheets spike

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-17, FR-18, FR-21, FR-22
**Files in scope**:
- src/ui/sheet_geometry.rs
**Agent**: rust-engineer
**Tech context**: Pure Rust rectangle maths, copied with its tests from spikes/chapter-sheets (not a path dependency)

**Description**:
Copies `spikes/chapter-sheets/src/sheet_geometry.rs` and its tests into the application crate and replaces constants by a `SheetMetrics` parameter struct (width, pad_x, pad_top, pad_bottom, narrow rule) that `PageTheme` fills later. Adds the cases for an empty chapter and a trailing chapter (inter-sheet space hangs on the previous chapter last paragraph), first sheet start `page.pad-top` plus 4 em head space, narrow-window rule below width plus 48 px. Never copies spike checks or fixtures. Out of scope: drawing.

**Test to write first** (TDD):
```
With metrics 720/72/70/90 and a window 1000 px wide: a chapter at y=0 gets x=140, width 720; at window width 700 the sheet narrows to `700-48` per the narrow rule. For three chapters with the middle one empty (one empty line high) rectangles are disjoint, ordered, and the empty one has height `pad_top + line + pad_bottom`; the last chapter empty still gets a full sheet. Property test over 100 seeded layouts: no two sheet rectangles overlap and every rectangle contains its chapter text range.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-56 passes: `cargo test --locked -p stesura ui::sheet_geometry`
- [ ] The lifted tests keep their original names plus the new cases
- [ ] No GTK type in the module
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 4.4 page geometry; bible 6.4 empty chapter row.

---

### TASK-12 — failure_text: variant-only wording for session outcomes

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-66, FR-70, NFR-09, NFR-12
**Files in scope**:
- src/ui/failure_text.rs
**Agent**: gnome-app-developer
**Tech context**: gettext/pgettext strings, exhaustive match without wildcard arm

**Description**:
One exhaustive `match` per type with no wildcard arm: `StorageFailure`, `FlushState`, `SessionError` (inner `Error` through `error_text::message`), `BoundaryRefusal`, `ChapterConflict`, `Reconciled`, plus banner titles, banner action labels and the details text per failure class (M6D-24). Texts carry no file path, OS error text or manuscript text. Uses `gettext`/`pgettext`/`ngettext` bound in `i18n.rs`; hardcoded strings are forbidden by `tests/test_catalogs.py`. Out of scope: catalogs (TASK-47).

**Test to write first** (TDD):
```
For every variant of each type the message is non-empty, contains none of `/`, `\\`, `os error`, `Permission denied`, and none of the characters of a probe manuscript text `È🌱漢é` carried inside the variant payload. Adding a variant must break the build (no wildcard arm: verified by a compile-fail note in rustdoc and by grep for `_ =>` in the file returning nothing). The details text of `ExternalChange` differs from that of `Unrecoverable`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-49 and U-50 pass: `cargo test --locked -p stesura ui::failure_text`
- [ ] `grep -n "_ =>" src/ui/failure_text.rs` returns nothing

---

### TASK-13 — accelerators.rs: one shortcut table and clash validation

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-02, FR-58, FR-59, FR-32, FR-48, FR-49, FR-51
**Files in scope**:
- src/ui/accelerators.rs
- src/ui/feature_actions.rs (import of SHELL_ACCELERATORS only)
**Agent**: gnome-app-developer
**Tech context**: GTK accelerators and GtkShortcutController scopes, libadwaita shortcuts

**Description**:
The single table of spec 5.1.11: action, accelerators, scope (window, page capture, BOOK pane), label msgid, shortcuts-dialog section, intentional-override flag. `SHELL_ACCELERATORS` is re-declared here (extended); `window.rs` switches to it in TASK-39, and `feature_actions.rs` imports it from here. `validate` rejects duplicates, clashes with the text view own bindings unless marked intentional override, clashes with feature action accelerators, and the reserved `<Primary><Shift>u`, `<Primary>period`, `<Primary>semicolon`. Out of scope: installing controllers (TASK-35 to 37).

**Test to write first** (TDD):
```
validate(table) == Ok. A table with `<Primary>z` on two actions returns Err(Duplicate). `<Primary>c` on a new action returns Err(TextViewClash). `<Primary>z` on `win.undo` marked override passes. `<Primary><Shift>u` returns Err(Reserved). Completeness: every action name of spec 5.1.11 is present, and `win.move-chapter-up` has scope BookPane. `<Alt>Left` is still present for `win.library`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-51 and U-52 pass: `cargo test --locked -p stesura ui::accelerators ui::feature_actions`
- [ ] Existing feature_actions tests still pass against the new constant
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 keyboard map.

---

### TASK-14 — edit_bridge decision table and paste sanitising (pure)

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-03, FR-04, FR-05, FR-07, FR-08, FR-09, FR-10
**Files in scope**:
- src/ui/edit_bridge/decision.rs
- src/ui/edit_bridge.rs (the `mod decision;` line only, already present)
**Agent**: rust-engineer
**Tech context**: Pure Rust classification of GTK buffer signal shapes against session outcomes

**Description**:
The pure half of the bridge (M6D-05, M6D-07): `sanitize_paste(&str) -> Cow<str>` (CRLF and lone CR to LF; NUL and U+FFFC removed) and `decide(signal_shape, outcome, refusal_state) -> BridgeAction` implementing the table of spec 5.1.8 (pass, stop, stop and replay session-first, stop and queue join, stop and replay per-chapter, apply report) including the "after a refusal in the same user action: stop" state. Plain values in, plain values out; no GTK.

**Test to write first** (TDD):
```
sanitize_paste("a\r\nb\rc") == "a\nb\nc"; sanitize_paste("x\0y\u{FFFC}z") == "xyz"; clean input returns Cow::Borrowed. decide(InsertInChapter, Applied) == Pass; decide(InsertInChapter, Err(e)) == StopWithToast(e); decide(DeleteExactSeparator, BoundaryKey(k)) == StopQueueJoin(k); decide(DeleteAcrossChapters, Applied) == StopReplayPerChapter; decide(any, _) with `refused == true` == Stop; decide(InsertText needing sanitising, _) == StopReplayAsPaste; `applying == true` == Return.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-42, U-43, U-44 and U-66 pass: `cargo test --locked -p stesura ui::edit_bridge::decision`
- [ ] Module imports no gtk item

---

### TASK-15 — --library-dir validation and launch options (pure)

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-72, FR-73
**Files in scope**:
- src/ui/library_dir.rs
**Agent**: rust-engineer
**Tech context**: Rust argument parsing, filesystem validation (create-only, no symlink)

**Description**:
`LaunchOptions` and `parse(args) -> Result<LaunchOptions, UsageError>` for `stesura`, `--library-dir DIR`, `--smoke [--expect-locale it]`, `--keyboard-smoke LIBRARY-DIR REPORT` and (feature `fixture`) `--measure-editor FIXTURE REPORT`, per spec 5.1.10; `--library-dir` DIR must be absolute, must not exist, its parent must exist and the final component must not be a symlink; the default stays `<XDG data dir>/stesura-development/library` (FR-72). Errors give a usage text and exit 1 with nothing touched. `main.rs` wiring belongs to TASK-39.

**Test to write first** (TDD):
```
parse(["stesura"]) == Default; parse(["stesura","--library-dir","/tmp/x/new"]) with /tmp/x existing and new absent == LibraryDir("/tmp/x/new"); with the directory existing returns Err(Exists); a relative path returns Err(Relative); a missing parent returns Err(NoParent); a symlink final component returns Err(Symlink). `--measure-editor` without feature `fixture` returns Err(Unknown). The parse function touches nothing on disk on error (temp dir listing unchanged).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-63 passes: `cargo test --locked -p stesura ui::library_dir`
- [ ] Usage text lists every option of spec 5.1.10

---

### TASK-16 — caret_memory: caret, selection and scroll snapshot and restore

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-50, FR-57
**Files in scope**:
- src/ui/caret_memory.rs
**Agent**: gnome-app-developer
**Tech context**: GtkTextView iterators, adjustments, SelectionSnapshot moved from projected_action.rs

**Description**:
Takes `SelectionSnapshot` (copied, not imported; `projected_action.rs` is removed in TASK-39) and adds `CaretMemory`: capture caret, selection (including backwards selection) and the vertical adjustment value; restore them after a pane, popover, menu or dialog excursion; remember per book id for the library return within one run (FR-57). Pure maths separated from widget calls so the decision part is testable without GTK.

**Test to write first** (TDD):
```
Pure part: snapshot(insert=120, bound=80, scroll=340.0) restores to insert 120, bound 80 (backwards selection preserved) and scroll 340.0; a snapshot with an offset beyond the buffer length clamps to the end and reports `Clamped`; per-book memory stores two books independently and returns None for an unknown id. Widget scenario for TASK-40: excursion to the BOOK pane and back leaves insert, bound and scroll equal.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-61 passes: `cargo test --locked -p stesura ui::caret_memory`
- [ ] No `RefCell` borrow held across a buffer or adjustment call
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 focus return rule; NAT-04.

---

### TASK-17 — Go to popover and title matching

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-54
**Files in scope**:
- src/ui/go_to.rs
**Agent**: gnome-app-developer
**Tech context**: GtkPopover with entry and list, case-folding substring/prefix match

**Description**:
`match_titles(query, chapters) -> Vec<Match>` (case- and accent-insensitive substring, prefix first, stable order) and the Go to popover widget: entry, list of matching chapter titles, Enter jumps, Esc closes and returns focus, an empty result shows the translated text 'No chapter matches'. The popover takes chapters as plain `(Uuid, String)` values and returns the chosen id through a callback; it reads no other module. Wiring `win.go-to` is TASK-37.

**Test to write first** (TDD):
```
Chapters ["Arrival","Èmigrazione","Middle"]: match_titles("em", ...) returns ["Èmigrazione"]; match_titles("", ...) returns all three in order; match_titles("zzz", ...) returns []. An untitled chapter is matched by the translated 'Untitled chapter'. Prefix matches rank before substring matches (["Theme","Them"] with query "the" returns Theme, Them in prefix order, then others).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-62 passes: `cargo test --locked -p stesura ui::go_to`
- [ ] Popover widget code compiles with the `no-match` state present
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 Go to popover, GoTo/no-match.

---

### TASK-18 — CI floor for the root crate and keyboard-script unit tests

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-79, NFR-10
**Files in scope**:
- .github/workflows/application.yml (root-crate test step and keyboard-script unit-test step only)
- tests/test_packaging.py (workflow gates only)
**Agent**: infra-ops
**Tech context**: GitHub Actions workflow, counted test floor, Python contract test with mutation tests

**Description**:
Tech debt: the counted CI floor covers only `stesura-core`. Adds a `cargo test --locked -p stesura` step that counts passed and ignored tests like the core step (floor = the count measured now, written down in the commit message; raised to the final count by TASK-46), `ignored == 0`, and a step that runs the keyboard-script unit tests (`python3 -m unittest` for the script, no display). `tests/test_packaging.py` pins both steps and rejects mutations: step removed, floor lowered, `continue-on-error`. Path filter unchanged. Runs after TASK-02 because both edit `tests/test_packaging.py`.

**Test to write first** (TDD):
```
Mutation tests in test_packaging.py: workflow with the root-crate step removed fails; with the floor lowered by 1 fails; with `continue-on-error: true` fails; unmodified workflow passes. Locally run the counting awk against `cargo test --locked -p stesura 2>&1` output and assert `passed >= floor` and `ignored == 0`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `python3 tests/test_packaging.py` passes with the three mutation tests
- [ ] The floor value equals the observed local count at the time of the commit (not invented)
- [ ] Workflow YAML parses (`python3 -c "import yaml,sys; yaml.safe_load(open(...))"`)

---

### TASK-19 — Core formatting: toggle marks and set block look

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01, TASK-06
**Spec refs**: FR-42, FR-43, FR-44
**Files in scope**:
- crates/stesura-core/src/document/format.rs
- crates/stesura-core/src/editing_session/formatting.rs
- crates/stesura-core/src/editing_session.rs (pub use for BlockLook, FormatRequest only)
**Agent**: rust-engineer
**Tech context**: Rust document model editing (Mark nesting, ParagraphStyle, Block::Verse), session history

**Description**:
`EditingSession::format(FormatRequest)` per spec 5.1.4 (M6D-11): `ToggleMark` (on when any typed scalar in the range lacks the mark, otherwise off, canonical renesting, Strong around Emphasis) and `SetLook` (Body, Flush, Poetry: touched paragraphs and stanzas of one chapter become one stanza, one line per paragraph). A format edit never changes the visible text, is memory-only, is its own closed history entry and is written by the next flush. Refusals: `ProtectedContent` for ranges touching an unknown inline or block and for Poetry over an empty paragraph or a paragraph starting with space or tab; `Unchanged` for an empty range or a look already in place. Out of scope: scene break and stanza end (TASK-20).

**Test to write first** (TDD):
```
Chapter `Hello world`; ToggleMark(Strong, 0..5): layout marks == [Strong 0..5], text unchanged, `report` has `old.len()==new_len` over 0..5, one history entry, Undo restores no marks. Toggling again turns it off. Strong over `hello` then Emphasis over 2..8 yields canonical nesting accepted by `Paragraph::new`. SetLook(Poetry) over a 2-paragraph range yields a stanza with 2 lines; over an empty paragraph returns ProtectedContent and changes nothing. Markdown round trip: flush, reopen, `layout` equal (U-30).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-24 to U-30 and MR-03 pass: `cargo test --locked -p stesura-core editing_session::formatting document::format`
- [ ] Memory-only edit: no disk write until flush (observed through the store hook)

---

### TASK-20 — Core scene break, stanza end and chapter from scene break

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01, TASK-06
**Spec refs**: FR-39, FR-40, FR-38
**Files in scope**:
- crates/stesura-core/src/document/scene.rs
- crates/stesura-core/src/editing_session/scene_commands.rs
- crates/stesura-core/src/editing_session.rs (pub use line only if needed)
**Agent**: rust-engineer
**Tech context**: Rust document model editing, structural composite behind the barrier

**Description**:
`insert_scene_break(at)` (empty text paragraph becomes a scene break followed by an empty body paragraph, caret into it, report `old: at..at, new_len: 2`), `end_stanza(at)` (stanza ends after the line, empty body paragraph follows, later lines form a stanza after it, `new_len: 1`) and `chapter_from_scene_break(at)` (removes the break and splits so a new untitled chapter starts with that paragraph; one history entry as a composite behind the barrier) per spec 5.1.4 and M6D-14. Files differ from the spec scope `formatting.rs` so TASK-19 and this task stay disjoint (recorded in section 6).

**Test to write first** (TDD):
```
Chapter `A\n\n` (second paragraph empty): insert_scene_break at the empty paragraph returns Applied, layout blocks == [Paragraph, SceneBreak, Paragraph(empty)], caret in the last, one Undo restores the original. Not on an empty paragraph returns InvalidLocation and changes nothing. end_stanza at the end of line 1 of a 2-line stanza yields stanza(1 line), empty body paragraph, stanza(1 line). chapter_from_scene_break at the empty paragraph after a break yields two chapters, the second untitled and starting with an empty paragraph, one Undo restores one chapter; a position not after a break returns `Rejected(InvalidLocation)`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-31 to U-34 pass: `cargo test --locked -p stesura-core editing_session::scene_commands document::scene`
- [ ] All three commands are single history entries

---

### TASK-21 — ChapterRegistry: SpanMap plus per-chapter view state

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-05, TASK-06
**Spec refs**: FR-13, FR-53, FR-14
**Files in scope**:
- src/ui/chapter_registry.rs
**Agent**: gnome-app-developer
**Tech context**: Rust + GtkTextMark, UUID-keyed registry (no index-keyed parallel vectors)

**Description**:
`ChapterRegistry { spans: SpanMap, views: HashMap<Uuid, ChapterView> }` with `ChapterView { start: TextMark, head: Label, title, words, sheet: Option<SheetRect> }` (spec 5.1.7). `apply_report` is a GTK-free function that patches spans and per-chapter word counts incrementally from a `ChangeReport` without scanning the book (FR-53); structural reports use `SpanMap::diff` steps. Word counts use `count_words` on the touched chapters only. No `Ref` returned from any function.

**Test to write first** (TDD):
```
Given a registry for three chapters (words 3, 0, 5) and a report inserting "two more" (2 words) into chapter 1: `apply_report` yields words (3, 2, 5), total 10, spans equal `SpanMap::from_manuscript(after)`, and a counter of scanned chapters equals 1 (not 3). A structural report moving chapter 2 to the front yields the reordered ids with unchanged word counts and zero full scans. An unknown chapter in a report returns InvalidLocation and leaves the registry unchanged.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-58 passes: `cargo test --locked -p stesura ui::chapter_registry`
- [ ] Scan counter test shows work bounded by touched chapters
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.4 chapter head space.

---

### TASK-22 — format_tags: GtkTextTag mapping from ChapterLayout

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-06, TASK-10
**Spec refs**: FR-23, FR-24, FR-28, FR-42, FR-43
**Files in scope**:
- src/ui/format_tags.rs
**Agent**: gnome-app-developer
**Tech context**: GtkTextTagTable, Pango metrics from PageTheme

**Description**:
The tag table of the Manuscript page: bold, italic, underline, strike, body indent (2 em, first paragraph of a chapter or scene and flush paragraphs 0), flush, poetry inset (2.5 em each side, no indent), scene-break (centred, `page.ornament`, 1.5 em above and below), kept-inline (non-editable), chapter gap. Metrics come from `PageTheme`, never from constants. A pure function maps a `ChapterLayout` to `(range, tag name)` pairs, tested without GTK.

**Test to write first** (TDD):
```
Given a layout with blocks [Paragraph(Body){opens_section}, Paragraph(Body), Paragraph(Flush), StanzaLine, SceneBreak] and a Strong run 0..5: mapping returns `indent-none` for block 0, `indent` for block 1, `flush` for block 2, `poetry` for the stanza line, `scene-break` for the break, and `bold` 0..5. Tag metrics: indent equals 2 em at 17 px (34 px) and poetry inset 2.5 em (42.5 px) at zoom 1.0 and scale with zoom 1.5.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-57 passes: `cargo test --locked -p stesura ui::format_tags`
- [ ] No colour literal in the file (U-55 scan passes)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 4.3 type.body.indent, type.body.line-height, type.poetry.inset; bible 6.4 scene break and read-only content.

---

### TASK-23 — save_banner: BannerModel and AdwBanner presenter

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-12
**Spec refs**: FR-60, FR-61, FR-62, FR-63, FR-64, FR-65, FR-66, FR-67, FR-69
**Files in scope**:
- src/ui/save_banner.rs
**Agent**: gnome-app-developer
**Tech context**: AdwBanner, AdwAlertDialog details, live region, pure model from FlushState

**Description**:
`BannerModel::from_state(&FlushState) -> BannerModel` (pure, M6D-17) and the presenter that only applies the model: `Clean`/`Dirty` hidden; `Failed(NothingWritten|PartiallyPublished|RecoveryRequired)` -> TryAgain + ShowDetails; `Failed(ExternalChange)` -> KeepMine, ReloadAndReapply, ShowDetails; `Failed(Unrecoverable)` -> CopyAll, Reopen, ShowDetails. The first action is the banner button and the others sit in a menu button beside the text (CANON GAP recorded). Banner text comes from `failure_text`. The banner never takes keyboard focus and is announced through a live region. Banner visibility is re-evaluated on every poll, not from one return value. Details dialog shows the translated explanation with no path, OS text or manuscript text.

**Test to write first** (TDD):
```
from_state(Clean).visible == false; from_state(Dirty).visible == false; from_state(Failed(NothingWritten)).actions == [TryAgain, ShowDetails]; ExternalChange -> [KeepMine, ReloadAndReapply, ShowDetails]; Unrecoverable -> [CopyAll, Reopen, ShowDetails]. Sequence Failed -> Clean (after a successful retry) hides the banner on the next evaluation. Presenter scenario (TASK-41): showing the banner leaves the focus widget unchanged.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-45 and the presenter-transition test pass: `cargo test --locked -p stesura ui::save_banner`
- [ ] Every `FlushState` and `StorageFailure` value maps to a model (exhaustive match, no wildcard)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.8 Feedback/save-error; bible 8 live regions.

---

### TASK-24 — flush_pump and close_guard

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-08, TASK-12
**Spec refs**: FR-15, FR-16, FR-68, FR-62
**Files in scope**:
- src/ui/flush_pump.rs
- src/ui/close_guard.rs
**Agent**: gnome-app-developer
**Tech context**: glib timeout_add_local_once, FlushState polling, AdwAlertDialog

**Description**:
`FlushPump` (M6D-16): one `glib::timeout_add_local_once` armed at `next_flush_deadline`, re-armed after every state-changing session call and after each `poll`; maps the polled `FlushState` to a snapshot for banner and status. `wait_clean(budget, done)` requests a flush and waits for `Clean` through the pump for at most the 2 s budget while the page stays responsive (outcome `Clean`, `Failed`, `TimedOut`); `flush_and_wait` is never called while typing. `close_guard::decide(&WaitOutcome) -> CloseDecision` (Proceed, AskDiscard) and an `AdwAlertDialog` with 'Cancel' (default and close response) and 'Close without saving' (`.destructive-action`). The pump decision function is pure.

**Test to write first** (TDD):
```
Pump decision: dirty state with deadline d returns Arm(d); clean returns Disarm; after `poll` yields Failed(ExternalChange) the decision is Disarm (no automatic retry). close_guard::decide(Clean) == Proceed; decide(Failed(_)) == AskDiscard; decide(TimedOut) == AskDiscard. Wait outcome with injected clock: dirty session, budget 2 s, flush completes at 0.5 s -> Clean; completes never -> TimedOut at 2 s.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-47 and U-48 pass: `cargo test --locked -p stesura ui::flush_pump ui::close_guard`
- [ ] `grep -rn "flush_and_wait" src/ui/flush_pump.rs` shows no call on the typing path
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.8 Feedback/irreversible AdwAlertDialog.

---

### TASK-25 — corner_status and chrome_dimming

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-10
**Spec refs**: FR-52, FR-55, FR-56
**Files in scope**:
- src/ui/corner_status.rs
- src/ui/chrome_dimming.rs
**Agent**: gnome-app-developer
**Tech context**: Libadwaita label placement, polite live region, state machine with injected time

**Description**:
Corner status: text model (chapter and position bottom left; total words and save state bottom right) and placement (desk, open pane footer, header subtitle below 600 sp), exposed as a polite live region. Chrome dimming: pure state machine; after 1.5 s of typing the header bar, panes and corner status fade to `chrome.dimmed-opacity` 0.55 over `motion.dim` 400 ms; pointer motion, chrome focus or a shortcut restores at once. Time comes from the caller (no timer in the model).

**Test to write first** (TDD):
```
corner text: chapter "Arrival", line position 3, words 1,204 total 150,000, state Saved -> left "Arrival · 3", right "150,000 words · Saved" (translated templates with `{placeholders}`); state Failed -> right shows "Not saved". Dimming: typing events at t=0..1.4 s keep Normal; at t=1.5 s the state is Dimming; pointer motion at t=2 s returns Normal immediately; chrome focus likewise; no typing after Normal for 10 s stays Normal.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-59 and U-60 pass: `cargo test --locked -p stesura ui::corner_status ui::chrome_dimming`
- [ ] Placement rule covers desk, pane footer and subtitle
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.2 CornerStatus/desk, pane-footer, subtitle, dimmed; chrome.dimmed-opacity 0.55, motion.dim 400 ms.

---

### TASK-26 — BOOK and MARGIN panes

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-10
**Spec refs**: FR-46, FR-47, FR-31, FR-33, FR-32
**Files in scope**:
- src/ui/book_pane.rs
- src/ui/margin_pane.rs
**Agent**: gnome-app-developer
**Tech context**: AdwOverlaySplitView sidebar content, GtkListBox .navigation-sidebar, drag source/drop target

**Description**:
BOOK pane: `.navigation-sidebar` list of chapters with title and word count, highlights the caret chapter, follows structural changes through `refresh(&Snapshot)`, activating a row asks the editor to move the caret (callback), a 'New chapter' row at the bottom, drag-and-drop row reordering and 'Move up'/'Move down' menu entries (Shift+Ctrl+Up/Down scoped to the pane). MARGIN pane: caret chapter title and word count only, no control for a feature that does not exist yet. Panes never read another module widgets.

**Test to write first** (TDD):
```
Snapshot of three chapters (titles Arrival, untitled, Middle; words 10, 0, 5) with caret chapter 2 renders rows ["Arrival · 10","Untitled chapter · 0","Middle · 5"], row 2 selected. Refresh with a reorder snapshot updates row order without rebuilding unaffected rows. A drag from row 0 to row 2 emits `move(chapter, 2)`. MARGIN shows "Untitled chapter" and 0 words for chapter 2. Row minimum height at least 34 px.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Pure row-model tests pass: `cargo test --locked -p stesura ui::book_pane ui::margin_pane`
- [ ] Widget behaviour is covered by TASK-40 scenarios S9 and S12
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.3 SidePanes/current-chapter; pane rows at least 34 px high.

---

### TASK-27 — ManuscriptView: GtkTextView subclass with sheets below text

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-10, TASK-11
**Spec refs**: FR-17, FR-18, FR-19, FR-25, FR-26, FR-27, FR-02, FR-04
**Files in scope**:
- src/ui/manuscript_view.rs
- src/ui/style.rs
**Agent**: gnome-app-developer
**Tech context**: GObject subclass of GtkTextView, snapshot_layer(BelowText), paste_clipboard override, capture key controller, event-driven layout

**Description**:
`ManuscriptView` (M6D-19): draws the desk and one sheet per visible chapter in `snapshot_layer(BelowText)` using `sheet_geometry` and `PageTheme` (only visible chapters measured); layout work driven by the vertical adjustment, `notify::width`, zoom, the end of a buffer apply and style changes, each queuing a draw; no `add_tick_callback` anywhere in `src/`. Native GTK undo disabled (`set_enable_undo(false)`), `paste_clipboard` overridden to hand the clipboard text to a callback instead of letting GTK insert it, `.page-surface` class applied, zoom API 50 %..200 %, capture-phase `GtkShortcutController` slot for Undo/Redo/Ctrl+PageUp/Down (installed by TASK-35/37). `style.rs` keeps chrome-only CSS; the serif rule moves to `page_theme.rs`. Loads the page stylesheet once.

**Test to write first** (TDD):
```
GTK scenario test input (run in TASK-40 S8, helper function unit-tested here without a display): visible-chapter selection for a viewport y 1000..1800 over 100 chapters returns only the chapters intersecting it (count < 5). `grep -rn "add_tick_callback" src/` returns nothing (test scans). Native undo: `buffer.enable_undo()` is false after `ManuscriptView::new`, so the text view `text.undo` action is insensitive. High-contrast theme draws the sheet edge with 1 px ink colour (helper returns Some(edge) only when high contrast).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo test --locked -p stesura ui::manuscript_view` passes (visible range, edge helper)
- [ ] Tick-callback scan test passes
- [ ] Compiles with `cargo build --locked -p stesura`
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 4.4 sheet, desk, edge; bible 4.5 high contrast; bible 6.4 ManuscriptPage/default.

---

### TASK-28 — AdwShortcutsDialog built from the shortcut table

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-13
**Spec refs**: FR-58, FR-59, NFR-13
**Files in scope**:
- src/ui/shortcuts_dialog.rs
**Agent**: gnome-app-developer
**Tech context**: AdwShortcutsDialog, GNOME runtime libadwaita availability

**Description**:
Builds the shortcuts dialog from `accelerators.rs` sections so the table is the single source for registration, clash test and help (KEY-06); `win.show-shortcuts` (`<Primary>question`) opens it. Also records widget availability (NFR-13): at smoke startup `AdwBanner`, `AdwOverlaySplitView`, `adw::Breakpoint`, `AdwAlertDialog` and `AdwShortcutsDialog` types exist (the check function lives here and is called by TASK-40). Out of scope: installing the action (TASK-37).

**Test to write first** (TDD):
```
Given the table, `sections()` returns every action of spec 5.1.11 that has a label, grouped by section, with accelerators rendered as the table strings; an action missing a label makes the function return Err(MissingLabel). `runtime_widgets_available()` returns the list of missing type names, empty on the CI libadwaita.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Pure section-building tests pass: `cargo test --locked -p stesura ui::shortcuts_dialog`
- [ ] The availability check is reachable from the smoke (called in TASK-40)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 shortcuts window.

---

### TASK-29 — buffer_render: fill and retag under the applying guard

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-06, TASK-21, TASK-22
**Spec refs**: FR-01, FR-12, FR-14, FR-24, FR-28
**Files in scope**:
- src/ui/buffer_render.rs
**Agent**: gnome-app-developer
**Tech context**: GtkTextBuffer, GtkTextChildAnchor, applying guard, no RefCell borrow across buffer writes

**Description**:
`fill(editor, layouts)` fills the buffer from layouts (text, one `GtkTextChildAnchor` per U+FFFC so buffer offsets equal core offsets, tags, marks per chapter) and `retag(editor, layout, range)` (M6D-12, M6D-13). Scene break label '⁂' in `page.ornament`, unknown block as a focusable read-only 'Kept as in the file' widget with a dashed 1 px edge, placeholder chip, anchor without widget. Each function sets and clears `BookEditor::applying` itself in a visible block and never holds a `Ref` across a write. To stay independent of `book_editor.rs` (TASK-33 composes it), the functions take explicit parameters (the `GtkTextBuffer`, the applying guard `&Cell<bool>`, the registry `&RefCell<ChapterRegistry>` and the theme) instead of `&BookEditor`; this deviation from spec 5.1.7 is recorded in section 6.

**Test to write first** (TDD):
```
GTK-free part: a pure planner turns layouts [chapter A "ab", chapter B empty, chapter C "È🌱"] into a write plan whose total scalar length (including 2 separators) equals `project().text.chars().count()` and whose anchor positions equal the U+FFFC offsets of the projection. Scenario for TASK-40 S1: after `fill` the buffer `get_slice` equals `project().text` (anchors read as U+FFFC). `retag` over a range changes only tags, never text.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Plan tests pass: `cargo test --locked -p stesura ui::buffer_render`
- [ ] Applying guard set and cleared inside each function (asserted by a test hook counter)
- [ ] `allow(dead_code)` used here carries the `// M6-TEMP` marker only
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.4 ManuscriptPage/read-only-content; scene break ornament.

---

### TASK-30 — buffer_render apply: report patching, structural diff, caret and reveal

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-05, TASK-06, TASK-21, TASK-22
**Spec refs**: FR-11, FR-12, FR-13, FR-37, FR-14
**Files in scope**:
- src/ui/buffer_render/apply.rs
**Agent**: gnome-app-developer
**Tech context**: ChangeReport application to GtkTextBuffer, SpanMap::diff steps, mismatch detection

**Description**:
`apply(buffer, guard, registry, report, layouts, caret, reveal) -> Result<(), RenderMismatch>` (M6D-09): text reports patch only the touched chapters (replace range, retag), structural reports apply the ordered `SpanMap::diff` steps (remove, insert, move, text) without refilling the book; after apply it restores the caret, scrolls the place into view and returns `RenderMismatch` when registry and buffer disagree so the caller runs `verify_full`. A full refill from the projection is the fallback and the path used at open. The write plan (which ranges to delete and insert, in which order) is a pure function.

**Test to write first** (TDD):
```
Pure plan: report replacing 3..5 in chapter 2 of [4,6,2 scalars] yields a single replace op at buffer offset 4+1+3..4+1+5; a Reorder structural report moving the last chapter first yields steps [Remove(C), Insert(C, index 0)] and the resulting length equals the projection length; a report naming an unknown chapter yields Err(RenderMismatch) without any write op. Counter: an Undo of a 1-chapter typing edit touches 1 chapter and refills 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Plan tests pass: `cargo test --locked -p stesura ui::buffer_render::apply`
- [ ] Structural apply never refills the whole buffer in the test counter (refill count 0)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.4.

---

### TASK-31 — Chapter heads, heading role and Rename popover

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-10, TASK-27
**Spec refs**: FR-20, FR-21, FR-22, FR-29, FR-30
**Files in scope**:
- src/ui/chapter_heads.rs
- src/ui/rename_popover.rs
**Agent**: gnome-app-developer
**Tech context**: Overlay labels positioned by buffer coordinates, AT-SPI heading role level 1, GtkPopover with entry

**Description**:
Chapter head overlays in the space above the first paragraph, outside the buffer text; event-driven positioning (no tick). Untitled chapters reserve the head space with no text and expose 'Untitled chapter' as the accessible name. Each head is a level-1 heading in the accessibility tree. `win.rename-chapter` (F2) opens an inline entry popover anchored to the head; the title is validated (non-empty trimmed text or empty = untitled) and returned by callback, stored outside the body text and offsets. Empty chapter shows head, `page.pad-top`, one empty line, `page.pad-bottom`, caret on the empty line.

**Test to write first** (TDD):
```
Pure: `validate_title("  Arrival  ") == Ok(Some("Arrival"))`, `validate_title("   ") == Ok(None)` (untitled), a title with U+FFFC or a newline returns Err(Invalid). Head position function: head top = sheet top + `pad_top` + 4 em; the first paragraph starts 2 em below the head; for an untitled chapter the same space is reserved. Accessible-name function returns 'Untitled chapter' for None. Widget scenario (TASK-40 S10): AT-SPI readback finds one heading level 1 per chapter.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo test --locked -p stesura ui::chapter_heads ui::rename_popover` passes
- [ ] U-64 passes (title validation)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.4 chapter head, type.chapter-head (body font, 1.6 em, page.ink-muted, centred, 4 em above, 2 em below); empty chapter row.

---

### TASK-32 — Project window composition: header, split views, banner overlay

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-23, TASK-25, TASK-26, TASK-27
**Spec refs**: FR-45, FR-48, FR-56, FR-60, FR-52
**Files in scope**:
- src/ui/project_window.rs
**Agent**: gnome-app-developer
**Tech context**: AdwHeaderBar, nested AdwOverlaySplitView, AdwBanner overlay, adw::Breakpoint

**Description**:
Builds `ProjectPage` (cloned widget handles, no RefCell): `AdwHeaderBar` over two nested `AdwOverlaySplitView`s (outer: BOOK at the start; inner: MARGIN at the end), content overlay holding the `AdwBanner` at the top, the page scroller and the corner status. Header centre shows the book title (single-view CANON GAP). `adw::Breakpoint`s: below 720 sp both split views collapse; below 600 sp the corner status moves into the header subtitle. Pane toggles are plain methods (F9, Shift+F9 wired in TASK-37). Primary menu entries (Format, Chapter) are created here as empty sections filled by actions.

**Test to write first** (TDD):
```
Pure layout decision: width 1000 -> panes docked, status on desk; width 700 -> panes overlay; width 500 -> status in subtitle and panes overlay. Scenario for TASK-40 S9: construct the window at three widths on Xvfb and read `collapsed` of each split view and the status parent. The BOOK pane is at the start and MARGIN at the end (`sidebar-position` end).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo test --locked -p stesura ui::project_window` (decision function) passes
- [ ] Widgets exist in the libadwaita of the runtime (NFR-13 check from TASK-28)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 Project window anatomy; breakpoint.narrow 720 sp, breakpoint.compact 600 sp; bible 6.8 banner placement.

---

### TASK-33 — BookEditor: per-book owner of session, registry and guard

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-05, TASK-07, TASK-08, TASK-21, TASK-23, TASK-24, TASK-29, TASK-30, TASK-31, TASK-32
**Spec refs**: FR-01, FR-12, FR-14, FR-15, FR-16, FR-37
**Files in scope**:
- src/ui/book_editor.rs
**Agent**: gnome-app-developer
**Tech context**: Rc<BookEditor> with RefCell session, Weak closures, ConsistencyStats, verify_full

**Description**:
`BookEditor` per spec 5.1.7 and M6D-01 to M6D-03, M6D-10: `open(library, id, page)` creates the `EditingSession`, fills the page through `buffer_render::fill`, builds the registry and arms the pump; the interface keeps only the book id. `refresh_chrome` updates panes, heads, status and banner from one snapshot; `verify_full` compares buffer and projection (full text in debug builds after every applied edit, per-edit span and count check in release, full compare at structural events, on deactivation and before the closing flush) and refills on mismatch with a toast; `ConsistencyStats` counters; `close(self: Rc<Self>)` after the pump reported Clean. Borrow discipline: one session call, move outcome out, drop borrow, then write the buffer; every closure captures `Weak<BookEditor>`.

**Test to write first** (TDD):
```
GTK-free parts: `ConsistencyStats` counters and the `verify_full` decision function (equal -> no refill; length mismatch -> refill and toast; text mismatch with equal length -> refill). Scenario S1 (TASK-40): open a 3-chapter library; `editor.verify_full()` is true, the interface holds no `OpenedBook` (`grep -rn OpenedBook src/ui` returns only comments or nothing), and closing a clean editor returns Ok. Error: `close` on a session whose flush fails returns `CloseBlocked` holding the StorageFailure while the editor stays usable.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] U-65 passes: `cargo test --locked -p stesura ui::book_editor`
- [ ] No function returns a `Ref` or `RefMut`; no `Mutex` in the crate
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 project window; Feedback/save-error.

---

### TASK-34 — edit_bridge wiring: buffer signals to session calls

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-07, TASK-14, TASK-33
**Spec refs**: FR-03, FR-04, FR-05, FR-06, FR-07, FR-08, FR-09, FR-10, FR-14
**Files in scope**:
- src/ui/edit_bridge.rs
**Agent**: gnome-app-developer
**Tech context**: GtkTextBuffer signal handlers, stop_signal_emission_by_name, glib::idle_add_local_once, IM commit

**Description**:
`connect(editor, buffer)` per M6D-05 to M6D-07 and the table of spec 5.1.8: `begin-user-action` / `end-user-action` call `begin_user_action` / `end_user_action(Commit|Abandon)`; `insert-text` and `delete-range` inside one chapter go through `EditingSession::replace` with positions resolved by the registry (M6D-04, the entry point differs from FR-03 text by design); a refused edit is stopped before GTK applies it and shows a toast; a deletion of exactly a separator is stopped and the join is queued with `idle_add_local_once`; a cross-chapter deletion is stopped and replayed as one deletion per chapter under the guard; paste and any text needing sanitising are session-first with source Paste; IME commit is one typing edit; a refused join shows a non-modal announced message. Every handler returns at once when `applying` is set. If the file exceeds about 300 complexity, split into `edit_bridge/cross_chapter.rs` by responsibility.

**Test to write first** (TDD):
```
Scenario assertions run in TASK-40 (S2, S3) through real buffer signals: typing "a" at chapter 2 offset 3 results in session text equal to buffer text and 1 history entry; select-all and delete across 3 chapters results in 3 empty chapters with titles intact; Backspace at the start of an untitled chapter merges two chapters (one Undo step); in a titled chapter it leaves text, caret and history unchanged and shows the refusal message. Unit part here: the handler dispatch calls `decide` with the shapes of the table (a recording fake of the session outcome source).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo test --locked -p stesura ui::edit_bridge` passes
- [ ] No `RefCell` borrow alive across a buffer mutation (code review checklist in report)
- [ ] Handlers return immediately while `applying` is set (test hook counter equals 0 session calls during an apply)

---

### TASK-35 — edit_actions: Undo, Redo, marks, flush and poetry

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-13, TASK-19, TASK-33
**Spec refs**: FR-02, FR-11, FR-42, FR-43, FR-44
**Files in scope**:
- src/ui/edit_actions.rs
**Agent**: gnome-app-developer
**Tech context**: GAction on the window, GtkShortcutController capture phase, session undo/redo, format()

**Description**:
Installs `win.undo` / `win.redo` (Ctrl+Z, Shift+Ctrl+Z) on a capture-phase `GtkShortcutController` of the page so they win over the text view own bindings, enabled by `can_undo` / `can_redo`; applies the returned `HistoryStep` report to the buffer then restores the caret and scrolls into view; `win.bold`, `win.italic`, `win.underline` (Ctrl+B/I/U), `win.strike`, `win.flush`, `win.poetry`, `win.body-paragraph` (primary menu Format) call `EditingSession::format`; each is one Undo step and survives close and reopen. EC-05 limitation (typing after a toggle with no selection is not marked) is recorded for the checkpoint.

**Test to write first** (TDD):
```
Scenario S2/S5: type "ab" in chapter 1, press Ctrl+Z through the action: session text and buffer are empty and equal; Shift+Ctrl+Z restores "ab". Select "ab", Ctrl+B: `layout.marks == [Strong 0..2]`, text unchanged, one Undo removes the mark; close and reopen shows the mark. Ctrl+B with no selection leaves history unchanged (Unchanged). `win.undo` is insensitive on a fresh book. 50 grouped actions of text and structure undo in reverse order.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Action sensitivity decision tests pass: `cargo test --locked -p stesura ui::edit_actions`
- [ ] Capture-phase Undo wins over the text view `text.undo` (asserted in S12)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 menus; type.body.indent, type.poetry.inset.

---

### TASK-36 — chapter_actions: rename, new, move, split, merge and delete with toast

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-13, TASK-26, TASK-33
**Spec refs**: FR-29, FR-31, FR-32, FR-33, FR-34, FR-35, FR-36, FR-37
**Files in scope**:
- src/ui/chapter_actions.rs
**Agent**: gnome-app-developer
**Tech context**: Session execute() structural commands behind the flush barrier, AdwToast with Undo, idle after signal

**Description**:
Actions `win.rename-chapter` (F2), `win.new-chapter` (Shift+Ctrl+N [ASSUMED]; Split at the end of the current chapter), `win.move-chapter-up` / `win.move-chapter-down` (Shift+Ctrl+Up/Down scoped to the BOOK pane), `win.split-chapter`, `win.merge-previous` (`join_at_boundary`, typed refusals shown as a toast), `win.delete-chapter` (AdwToast with Undo, no confirmation dialog; the toast is dismissed by the next session change so its Undo always reverts the delete). Every structural command runs after the originating signal emission, behind the session barrier, as one history step, then updates registry, BOOK pane, heads and sheets from its report and restores the caret (M6D-15). Pane drag reorder calls the same move function.

**Test to write first** (TDD):
```
Book [A,B,C]: move-chapter-down on A yields [B,A,C], one Undo yields [A,B,C]. split-chapter at the caret inside B "xyz|w" yields B "xyz" and an untitled chapter "w" (one Undo step). merge-previous on an untitled second chapter yields one chapter; on a titled chapter returns BoundaryRefusal, both chapters kept, history unchanged. delete-chapter on a one-chapter book is insensitive; on a 2-chapter book it removes the chapter, shows a toast whose action restores it, and typing then dismisses the toast.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Sensitivity and command-routing tests pass: `cargo test --locked -p stesura ui::chapter_actions`
- [ ] Each command is exactly one history step (asserted through `can_undo` and one `undo()`)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.8 Feedback/reversible AdwToast with Undo.

---

### TASK-37 — navigation_actions: panes, regions, chapter jumps, zoom, Go to, dimming wiring

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-13, TASK-16, TASK-17, TASK-25, TASK-28, TASK-33
**Spec refs**: FR-27, FR-48, FR-49, FR-50, FR-51, FR-54, FR-55, FR-57, FR-58
**Files in scope**:
- src/ui/navigation_actions.rs
**Agent**: gnome-app-developer
**Tech context**: GAction, focus chain (F6), GtkAdjustment scroll, event controllers for pointer motion

**Description**:
`win.toggle-book-pane` (F9), `win.toggle-margin-pane` (Shift+F9), `win.next-region` / `win.previous-region` (F6 / Shift+F6, cycle page, corner status, BOOK, MARGIN, header bar, skipping closed panes), `win.previous-chapter` / `win.next-chapter` (Ctrl+Page Up/Down to the start of the previous or next chapter, scrolled into view), `win.go-to` (Ctrl+L), `win.zoom-in/out/reset` (Ctrl+plus/minus/0, 50 %..200 %), `win.show-shortcuts`; caret memory restore after any excursion (popover, menu, dialog) and on return from the library; pointer-motion and focus controllers feed `chrome_dimming`. Every action appears in the shortcuts dialog and has a keyboard test.

**Test to write first** (TDD):
```
Region order function: with BOOK closed, F6 from the page goes corner status -> MARGIN -> header -> page; Shift+F6 reverses. previous-chapter from chapter 3 offset 40 moves the caret to the start of chapter 2; at chapter 1 it is insensitive. Zoom: 8 presses of Ctrl+plus clamp at 200 %; Ctrl+0 returns 100 %. Excursion: open Go to, press Esc: caret, selection and scroll equal the snapshot (FR-50). 1.5 s of typing followed by a pointer move restores chrome opacity immediately.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Region-cycle, zoom and chapter-jump decision tests pass: `cargo test --locked -p stesura ui::navigation_actions`
- [ ] Every action listed in spec 5.1.11 for this module is registered (asserted by the accelerators completeness test)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 keyboard map, F6 region cycle; motion.dim 400 ms.

---

### TASK-38 — enter_controller: Enter key controller feeding the gesture

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-09, TASK-20, TASK-33
**Spec refs**: FR-38, FR-39, FR-40, FR-41
**Files in scope**:
- src/ui/enter_controller.rs
**Agent**: gnome-app-developer
**Tech context**: Capture-phase GtkEventControllerKey on the page, IM preedit state

**Description**:
Wires `EnterGesture` to a capture-phase key controller of the page: the first Enter lets GTK insert the line feed (normal typing path); the second, on the empty paragraph the first press made, calls `insert_scene_break`; the third calls `chapter_from_scene_break`; at the end of a stanza line the first press calls `end_stanza`. Any other key, caret move, edit from another source, pause beyond the grouping gap or an active preedit resets the count; keys during IME composition are ignored. Each press is its own Undo step. The module is separate from `manuscript_view.rs` and `edit_bridge.rs` so each keeps one responsibility (recorded in section 6).

**Test to write first** (TDD):
```
Scenario S5 through real key events: in an empty chapter type "A", Enter, Enter, Enter: buffer shows paragraph "A", a scene break glyph, then a new chapter; session has 2 chapters, Undo three times returns to one chapter with text "A". Typing "B" between presses resets the count (Enter, "B", Enter gives two paragraphs, no scene break). Enter during preedit does not advance the count.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo test --locked -p stesura ui::enter_controller` (context classification) passes
- [ ] Gesture needs exactly 1, 2 and 3 key presses for paragraph, scene break and chapter (NFR-08)

---

### TASK-39 — Integration: Workspace on BookEditor, library view, main.rs, removal of the old editor

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-15, TASK-24, TASK-28, TASK-34, TASK-35, TASK-36, TASK-37, TASK-38
**Spec refs**: FR-01, FR-71, FR-72, FR-73, FR-75, FR-45, FR-68, FR-57
**Files in scope**:
- src/ui/window.rs
- src/ui/library_view.rs
- src/main.rs
- src/ui.rs (remove old mod lines)
- src/ui/editor_view.rs (delete)
- src/ui/projected_action.rs (delete)
- src/ui/smoke/projected_group.rs (delete) and its mod/call line in src/ui/smoke.rs
- src/ui/error_text.rs (only if the one-chapter text becomes unreachable)
- `// M6-TEMP` allow lines in any src/ui/*.rs file created by tasks 9 to 38
**Agent**: gnome-app-developer
**Tech context**: GTK application window, library page stack, close-request guard, AdwApplication launch options

**Description**:
`Workspace` reduced to the library, the page stack and `RefCell<Option<Rc<BookEditor>>>`; `create_book` and `open_book` open a `BookEditor` (recovery before any session stays as is, new book opens with one empty chapter); close request and return to the library go through `close_guard` and the pump `wait_clean`; `main.rs` parses launch options with `library_dir`, runs the default library in `<XDG data dir>/stesura-development/library` or the validated `--library-dir`, dispatches `--measure-editor` (feature `fixture`) to `measure::run`; `SHELL_ACCELERATORS` is removed from `window.rs` (moved to accelerators); the page stylesheet is loaded once; old editor, projected action adapter and its smoke are deleted; every `// M6-TEMP` allow is removed and the stale `allow(dead_code)` in `window.rs` is deleted. Removes the one-chapter refusal path from the interface (FR-75).

**Test to write first** (TDD):
```
Smoke S1 and S11 (run via TASK-40): creating a book from the bookshelf opens the continuous editor with one empty chapter; re-opening a listed book works twice in one run (re-entrancy); `grep -rn "MultiChapterUnsupported\|refuses_two_chapters\|OpenedBook" src/ui` returns nothing outside comments. `stesura --library-dir /tmp/new-lib` runs against a fresh library; with an existing DIR exits 1 and prints usage with nothing touched. Closing a failed session keeps the window open and shows the alert with 'Cancel' default.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `cargo build --locked --workspace` and `cargo test --locked -p stesura` pass
- [ ] `grep -rn "M6-TEMP" src` returns nothing
- [ ] `grep -rn "add_tick_callback" src` returns nothing
- [ ] Existing smoke default run starts and exits 0 (golden diff is finalised in TASK-47)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. Named anchors for this task: bible 6.1 Project window; Feedback/irreversible.

---

### TASK-40 — Smoke: continuous-editor input path, structure, formatting, chrome, library

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-39
**Spec refs**: FR-78, FR-02, FR-03, FR-04, FR-05, FR-06, FR-07, FR-08, FR-09, FR-10, FR-11, FR-12, FR-17, FR-18, FR-19, NFR-05, NFR-07, NFR-08
**Files in scope**:
- src/ui/smoke/continuous_editor.rs
- src/ui/smoke.rs (only the golden line text constants if needed)
**Agent**: test-writer-fixer
**Tech context**: GTK smoke harness with real buffer signals, IM commit, clipboard, drag, AT-SPI readback

**Description**:
Fills `continuous_editor::run_all` with scenarios S1 to S5 and S8 to S12 of spec 7.2: open three chapters (buffer equals projection); typing, cut, paste, drag, delete, IME commit, Undo, Redo through real signals (`begin_user_action` is never used as a stand-in for typing); cross-chapter selection and boundary join; structure with Undo; formatting and Enter gestures; sheets, heads, typography, zoom, theme (S8); window chrome and panes at three widths (S9); AT-SPI readback (S10); library create and re-entrancy (S11); shortcuts (S12). Each scenario asserts, then prints one golden line with no counts or timings, in the order of spec 5.1.12. S8 to S10 golden lines are proposed (OQ-M6-QA-02, [ASSUMED]). Also calls the runtime widget availability check. The local run is observed; results are not claimed from Xvfb for Orca, IBus or Wayland.

**Test to write first** (TDD):
```
Each scenario is itself the test. Red first: before the scenario body exists the golden line is absent and the diff fails. Example S3: three chapters "a|", "b", "c"; select from chapter 1 offset 1 to chapter 3 offset 1 and press Delete: buffer equals projection `a\nb`-merged text, titles intact, 3 chapters remain; Backspace at the start of an untitled chapter 2 joins (one Undo step); refused in a titled chapter.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` exits 0 and prints the scenario lines in spec order
- [ ] 0 text differences between buffer and projection after every scenario (NFR-05), debug build
- [ ] Release-profile run (`cargo run --locked --release -p stesura -- --smoke`) also exits 0 (observed)

---

### TASK-41 — Smoke: save failure, banner, retry, reconcile, guarded close

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-39
**Spec refs**: FR-78, FR-60, FR-61, FR-62, FR-63, FR-64, FR-65, FR-66, FR-67, FR-68, FR-69, FR-70, NFR-06
**Files in scope**:
- src/ui/smoke/save_failure.rs
- src/ui/smoke/failure.rs
- src/ui/smoke/recovery.rs
**Agent**: test-writer-fixer
**Tech context**: Fixture-gated fault injection (cfg feature fixture), GTK smoke, injected clock

**Description**:
Fills `save_failure::run_all` with S6 (banner, retry, reconcile, guarded close) and S7 (partial publish recovered, text kept, fixture golden line) over the fixture-gated fault injection, never in the Flatpak build. Covers each `StorageFailure` class, `FlushState` and `SessionError` through the banner model plus a GTK scenario; asserts no automatic retry after `ExternalChange` and `Unrecoverable` over 10 minutes of injected clock; the banner appears without moving keyboard focus; unsaved prose stays visible and editable; `Copy all text` puts the whole manuscript on the clipboard; close with a failed state keeps the window open with 'Cancel' default. Adapts `failure.rs` and `recovery.rs` to `FlushState` (no `bool`-valued flush).

**Test to write first** (TDD):
```
Inject NothingWritten: type "abc"; banner visible with [Try again, Show details], focus widget unchanged, buffer still "abc"; clear the fault and press Try again: banner hidden, disk text "abc". Inject ExternalChange (rewrite the chapter file externally): banner shows [Keep my text, Load the file and reapply my edits]; no job starts in 10 minutes of injected clock; Keep my text reconciles and the next flush writes "abc". Unrecoverable: Copy all text puts the manuscript on the clipboard; closing keeps the window open.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura --features fixture -- --smoke` exits 0 (observed)
- [ ] Wording tests: no path or OS text appears in any banner or details string during the scenario
- [ ] Fault hooks are absent without `--features fixture` (`cargo build --locked -p stesura` has no reference)

---

### TASK-42 — Keyboard smoke: every action by keyboard alone

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-13, TASK-39
**Spec refs**: FR-58, FR-79, NFR-07
**Files in scope**:
- tests/keyboard_smoke.py
- src/ui/smoke/keyboard.rs
**Agent**: test-writer-fixer
**Tech context**: xdotool keyboard script, report vocabulary, 60 s budget

**Description**:
Adds keyboard steps for every action of spec 5.1.11 (chapter jump, F2, F6 cycle, F9, zoom, Go to, Undo, marks) within the 60 s budget, run twice; new `Action(name)` report lines, new names added to `FOCUS_NAMES` and the `Line` table test; `retry_steps` stays last; Python unit tests for the report vocabulary (U-68) are runnable without a display (the CI step is added by TASK-18).

**Test to write first** (TDD):
```
Python unit: the vocabulary test accepts every `Action(name)` of 5.1.11, rejects an unknown name, and `FOCUS_NAMES` contains every new report name. Smoke: `xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py` exits 0 within 60 s and reports `Action(win.undo)` after a typed edit.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Unit tests and the keyboard smoke pass (observed), twice
- [ ] `retry_steps` is still the last step

---

### TASK-43 — Measurement harness --measure-editor and core edit-path cost tests

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-04, TASK-39
**Spec refs**: FR-80, NFR-01, NFR-02, NFR-03, NFR-04
**Files in scope**:
- src/ui/measure.rs
- crates/stesura-core/src/editing_session/tests/ (a new file for the edit-path cost test only) and crates/stesura-core/src/editing_session/tests.rs (one `mod` line)
**Agent**: gnome-app-developer
**Tech context**: Feature-gated GTK measurement mode, timing percentiles, resident memory, hardware report

**Description**:
`stesura --measure-editor FIXTURE REPORT` (feature `fixture` only, works on a temporary copy of the fixture, never writes FIXTURE, refuses an existing REPORT) records hardware (CPU model, cores, RAM), toolchain, profile and flags, fixture content hash, then p50 and p95 of input-to-render, edit-handler time and sheet snapshot time, open time, closing-flush time and resident memory, typing at the start, middle and end of the book. Without a display it writes "not measured" with the reason. Adds the core test (L6) that bounds the per-edit cost of `replace` plus `SpanMap::apply` on the 150,000-word fixture; thresholds are enforced only when an environment switch is set (M5 pattern) and figures are always recorded. Counters: disk operations and `flush_and_wait` calls while typing must be 0.

**Test to write first** (TDD):
```
Harness unit: percentile function returns p50 of [1,2,3,4,100] == 3 and p95 == 100; the report refuses an existing path; fixture read-only (hash before equals hash after). Core test: 1,000 typing replaces over the fixture session record per-edit nanoseconds; with the env switch set the p95 is asserted below 10 ms, without it the figures are only printed. Counter test: during 200 typing edits `flush_and_wait` count == 0 and main-thread disk-op count == 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Pure percentile and report tests pass: `cargo test --locked -p stesura --features fixture ui::measure`
- [ ] `cargo test --locked -p stesura-core editing_session::` includes the cost test and passes
- [ ] No threshold is asserted unless the environment switch is set

---

### TASK-44 — Docs: install steps, owner check 1 checklist, README and documentation contract test

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02, TASK-04, TASK-39
**Spec refs**: FR-77, FR-81, NFR-07
**Files in scope**:
- docs/testing/install-test-build.md (new)
- docs/testing/owner-check-1.md (new)
- README.md (container/test-build section only)
- tests/test_documentation.py (new)
**Agent**: ui-designer
**Tech context**: Markdown documentation, Python documentation contract test; owner-run checklist with empty result fields

**Description**:
Writes the install steps for the release-profile bundle (download the CI artifact, `flatpak install --user --bundle`, isolated library under `stesura-development`, copying the synthetic fixture into that library, uninstall), states in plain words "development, not release", names only commands that exist in the repository; writes the owner check 1 checklist (writing, cross-chapter selection, scroll and resize, IME with IBus, Orca, keyboard-only use, 200 % text scale, high contrast, Wayland) with a step, expected result and an EMPTY result field for each MC-03 item plus version fields (GNOME, Wayland, IBus, Orca, GTK, libadwaita). No sentence claims Orca, IME or Wayland acceptance. The test is authored first and observed failing before the documents exist.

**Test to write first** (TDD):
```
tests/test_documentation.py: reads the three documents; install text contains "development, not release" and every command it names resolves to a file in the repository or a known tool; the checklist has for each MC-03 item a step, an expected result and a result field, every result field is empty, version fields exist, and no sentence matches claims such as "Orca works", "IBus passes", "accepted on Wayland". Mutation: filling a result field or adding "Orca verified" makes the test fail.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `python3 tests/test_documentation.py` passes with its two mutation cases
- [ ] Result fields are empty in the committed checklist
- [ ] The checklist states that owner check 1 stays open after the build

---

### TASK-45 — Canon: record gaps and decisions in the UI design bible

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-39
**Spec refs**: FR-82
**Files in scope**:
- docs/canon/ui-design-bible.md
**Agent**: ui-designer
**Tech context**: UI design bible documentation (bible 4.3, 6.1, 6.4, 6.8, 10.5)

**Description**:
Records the canon gaps found while building, each with its decision: hyphenation and justification (`type.body.align`, GtkTextView justifies but has no hyphenation guarantee, OQ-M6-09), refused-merge and refused-edit notice (short announced AdwToast without Undo, OQ-M6-14), single-view switcher (book title in the header centre, OQ-M6-12), drop cap (deferred), banner with more than one action (first action as banner button, others in a menu button), Shift+Ctrl+Up/Down scoped to the BOOK pane, Shift+Ctrl+N for New chapter, placeholders drawn as read-only chips until M7, and the reconciled empty-chapter row (bible 6.4). Edits only what the build decided; no invented tokens.

**Test to write first** (TDD):
```
A documentation check (extend tests/test_documentation.py is NOT in scope; use `grep`): `grep -c "CANON GAP" docs/canon/ui-design-bible.md` increases by the number of recorded gaps and each recorded gap names its decision and its spec id (OQ-M6-nn). The bible still parses as before (headings 4.x and 6.x intact: `grep -n "^## 6" docs/canon/ui-design-bible.md` unchanged count).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Every gap listed in the description has a dated entry with decision
- [ ] No token value in the bible is changed without a recorded reason
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-46 — CI gates: release-profile smoke, raised floors, fixture artifact, documentation test

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-18, TASK-40, TASK-41, TASK-42, TASK-44
**Spec refs**: FR-76, FR-78, FR-79, FR-74, NFR-10, NFR-11
**Files in scope**:
- .github/workflows/application.yml
- tests/test_packaging.py (workflow gates only)
**Agent**: infra-ops
**Tech context**: GitHub Actions application.yml, contract tests with mutation tests

**Description**:
Adds the release-profile smoke step, raises the root-crate floor to the observed count of passed tests (never lowered), keeps `ignored == 0` for both crates, runs `tests/test_documentation.py`, runs the long-book generator twice and compares content hashes, and uploads the fixture artifact; the path filter still triggers for `src/**`, `crates/**`, `tests/**`. `tests/test_packaging.py` pins each step with mutation tests (step removed, floor lowered, `continue-on-error`). `flatpak.yml` is not edited and not dispatched.

**Test to write first** (TDD):
```
test_packaging.py mutation cases: removing the release smoke step fails; lowering the root floor by 1 fails; `continue-on-error: true` on any new step fails; removing the fixture upload fails; unmodified passes. Local: the awk counter over `cargo test --locked -p stesura` output equals or exceeds the new floor and `ignored == 0`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `python3 tests/test_packaging.py` passes with all mutation cases
- [ ] The floor written equals the locally observed count (stated in the commit message)
- [ ] Workflow YAML parses

---

### TASK-47 — Catalogs, Italian translations and golden files

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-40, TASK-41, TASK-42
**Spec refs**: NFR-09, FR-75, FR-78
**Files in scope**:
- po/stesura.pot
- po/it.po
- po/en.po
- tests/golden/smoke-en.txt
- tests/golden/smoke-en-fixture.txt
- src/ui/error_text.rs (only to drop the one-chapter text if unreachable)
**Agent**: gnome-app-developer
**Tech context**: gettext catalogs po/stesura.pot po/it.po po/en.po, golden smoke output

**Description**:
Regenerates the template with `sh po/update-pot.sh`, translates every new msgid into Italian (with `ngettext` plural forms where used), removes the obsolete one-chapter msgid from all catalogs, writes the new golden lines (the first line now describes the session path; scenario lines in the order of spec 5.1.12) into both golden files from the observed smoke output, and keeps `tests/test_catalogs.py` green (no hardcoded user-visible string).

**Test to write first** (TDD):
```
`python3 tests/test_catalogs.py` fails before the catalog update (new msgids missing from `it.po`) and passes after. `diff <(xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke) tests/golden/smoke-en.txt` is empty; the Italian smoke `LANGUAGE=it LANG=it_IT.UTF-8 ... --smoke --expect-locale it` exits 0. `grep -c "Two chapters" po/*.po` is 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Catalog gate, golden diff (default and fixture) and Italian smoke pass (observed)
- [ ] Every new msgid has an Italian translation (no empty msgstr)
- [ ] Golden lines contain no counts or timings

---

### TASK-48 — Run the measurements on the release profile and record them

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02, TASK-04, TASK-43
**Spec refs**: FR-80, NFR-01, NFR-02, NFR-03, NFR-04
**Files in scope**:
- docs/testing/m6-measurements.md (new)
**Agent**: rust-engineer
**Tech context**: Release build, xvfb, --measure-editor, hardware and toolchain recording

**Description**:
Generates the fixture with `long_book`, builds `--release --features fixture`, runs `--measure-editor` under `xvfb-run -a dbus-run-session`, and records the report verbatim in `docs/testing/m6-measurements.md` with the hardware (CPU model, cores, RAM), toolchain, profile and flags, fixture hash and the run date. Compares each figure with the NFR-01..NFR-04 thresholds and states PASS, FAIL or NOT MEASURED honestly; development-host figures are labelled "not owner hardware". If the harness cannot run, the document says NOT MEASURED with the observed reason and no figure is invented.

**Test to write first** (TDD):
```
Expected observable: the report file exists, starts with the hardware block, contains p50 and p95 lines for input-to-render, edit-handler, snapshot, open time, closing flush and memory, and `sha256sum` of the fixture before and after the run is identical. A figure above a threshold is recorded as FAIL (not hidden).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] `docs/testing/m6-measurements.md` committed with the verbatim report
- [ ] Every NFR-01..NFR-04 line carries PASS, FAIL or NOT MEASURED
- [ ] No figure appears that is not in the observed report

---

### TASK-49 — Local gates A: Rust formatting, lints and workspace tests

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-45, TASK-46, TASK-47, TASK-48
**Spec refs**: NFR-10
**Files in scope**:
- any file created or modified by tasks 1 to 48 (fixes for gate failures only)
**Agent**: test-writer-fixer
**Tech context**: cargo fmt, clippy -D warnings, test floors, complexity and dead_code audit

**Description**:
Runs, in order, `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked -p stesura-core --no-default-features` (counted: passed at least 873 plus the tests added here, ignored 0), `cargo test --locked -p stesura` (counted against the root floor, ignored 0), `cargo test --locked --workspace --no-default-features` and `cargo test --locked --workspace --all-features`. Audits `grep -rn "allow(dead_code)\|M6-TEMP\|add_tick_callback" src crates` and measures aggregate cyclomatic complexity per new or changed file (500 limit; tool name and result recorded, or "not measured" if no tool). Fixes only failures in files of this milestone; each fix keeps the failing test first.

**Test to write first** (TDD):
```
Gate outputs are the test: each command exits 0; the two counted floors are met (observed counts written in the report); the audit grep returns no `M6-TEMP` and no `add_tick_callback`. A red gate is first reproduced, then fixed, then re-run.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] All six commands exit 0 (observed, not assumed)
- [ ] Counts reported verbatim
- [ ] Complexity per file under 500 or reported as not measured with the reason

---

### TASK-50 — Local gates B: smokes, keyboard smoke, Italian smoke, Python contract tests

**Wave**: 11
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-49
**Spec refs**: NFR-10, NFR-09, NFR-11, FR-78
**Files in scope**:
- any file created or modified by tasks 1 to 49 (fixes for gate failures only)
**Agent**: test-writer-fixer
**Tech context**: xvfb-run, dbus-run-session, golden diff, Python contract tests

**Description**:
Runs `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` and diffs stdout with `tests/golden/smoke-en.txt`; the same with `--features fixture` against `smoke-en-fixture.txt`; the release-profile smoke; `LANGUAGE=it LANG=it_IT.UTF-8 ... --smoke --expect-locale it` (needs `.mo` files and an Italian locale; if the locale is missing the gate is reported as not run, not passed); `xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py` twice; and `python3 tests/test_packaging.py`, `tests/test_flatpak.py`, `tests/test_features.py`, `tests/test_catalogs.py`, `tests/test_documentation.py`. Does not build or run a Flatpak locally. These results do not establish Orca, IBus or real Wayland behaviour.

**Test to write first** (TDD):
```
Gate outputs are the test: every diff empty, every Python test exit 0, keyboard smoke within 60 s on both runs. A gate that cannot run is reported "not run" with the observed reason.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Every listed gate observed exit 0 or reported as not run with the reason
- [ ] No result is claimed for Orca, IBus or Wayland

---

### TASK-51 — DEVELOPMENT.md M6 checkpoint (observed results only)

**Wave**: 12
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-44, TASK-45, TASK-48, TASK-50
**Spec refs**: FR-81, FR-82, FR-80, NFR-10
**Files in scope**:
- DEVELOPMENT.md
**Agent**: ui-designer
**Tech context**: DEVELOPMENT.md checkpoint writing; evidence discipline

**Description**:
Appends the Milestone 6 checkpoint: requirement IDs, files and decisions (M6D-nn), the deviations of this plan (section 6), the canon gaps and their decisions, the EC-05 limitation, the measurement figures copied from `docs/testing/m6-measurements.md`, the exact gate results copied from TASK-49 and TASK-50 reports, assumptions ([ASSUMED] items), remaining gaps and the next step. States explicitly: MC-03 owner check 1 was NOT performed and is to be done by the owner with `docs/testing/owner-check-1.md`; no Orca, IBus or Wayland result exists; CI results are not recorded as passed because they were not yet observed (TASK-53 adds them only after observing them). Latency figures are labelled development-host, not owner hardware.

**Test to write first** (TDD):
```
Review checks by grep: `grep -n "owner check 1" DEVELOPMENT.md` shows "NOT performed"; `grep -in "orca\|ibus\|wayland" DEVELOPMENT.md` in the M6 section appears only in statements of absence or in the owner checklist reference; every gate result line quotes an observed command exit code from TASK-49/50.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Checkpoint appended at the end of DEVELOPMENT.md and does not alter earlier checkpoints
- [ ] Owner check 1 recorded as NOT performed, to be done by the owner
- [ ] No unobserved CI or gate result is written as passed

---

### TASK-52 — Push the branch and open the draft pull request

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-51
**Spec refs**: NFR-11
**Files in scope**:
- git history of /home/stesura-dev/stesura-m6 (branch feature/m6-continuous-editor); no file edits
**Agent**: infra-ops
**Tech context**: git, gh CLI; owner authorized push and draft PR only

**Description**:
Re-reads the branch head and origin/main, rebases only if main moved (no force push), commits any uncommitted milestone files in small atomic commits with the attribution trailer, pushes `feature/m6-continuous-editor` and opens a DRAFT pull request into main whose body lists scope, requirement IDs, observed gate results, the NOT performed owner check 1, and the PR attribution line. No merge, no promotion out of draft, no `gh workflow run` (the Flatpak workflow runs on its own triggers if configured; no manual dispatch), no bypass of branch protection.

**Test to write first** (TDD):
```
Observable: `git rev-parse HEAD` equals `git rev-parse origin/feature/m6-continuous-editor` after the push; `gh pr view --json isDraft,baseRefName,headRefOid` shows isDraft true, base main and headRefOid equal to the pushed head. Error: a rejected push is reported, not forced.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] PR exists, is draft, base main, head equals the pushed SHA
- [ ] No merge and no workflow dispatch were performed
- [ ] PR body states owner check 1 is NOT performed

---

### TASK-53 — Single bounded foreground CI watch on the exact SHA

**Wave**: 14
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-52
**Spec refs**: NFR-11, NFR-10
**Files in scope**:
- no file edits (a short note may be appended to the PR as a comment only if the result is observed)
**Agent**: infra-ops
**Tech context**: gh run list/watch, exact SHA, no polling loop

**Description**:
Finds the run ids for the pushed SHA with `gh run list --branch feature/m6-continuous-editor -L 10` and, for each run triggered by the push or the PR, performs one bounded foreground `gh run watch <run-id> --exit-status` (a single wait per run, with the tool timeout, no repeated polling). Reports each workflow as success, failure, cancelled, skipped or not run (a workflow omitted by path filters is not run, not green). On a failure, reads the failed job log and reports the first failing step; does not fix inside this task. No Flatpak dispatch by hand.

**Test to write first** (TDD):
```
Observable: for each run id the report states its head SHA equals the pushed SHA and its conclusion as printed by `gh`; a timed-out or cancelled watch is reported as such and never as a pass.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (red observed; if red cannot be executed, say so in the report)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests
- [ ] Every run reported with SHA, URL and conclusion as observed
- [ ] Failures reported with the first failing step; no assumed results

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list (the two gate tasks TASK-49 and TASK-50 may fix gate failures in files of this milestone; TASK-39 may delete `// M6-TEMP` allow lines).
7. **Shared build rule.** Tasks of one wave share the worktree `/home/stesura-dev/stesura-m6` and one Cargo target directory. A task never leaves the workspace non-compiling: a TDD red phase is a failing assertion against a compiling stub, not a compile error; each task runs only its narrow test target (`cargo test --locked -p stesura-core <module>` or `cargo test --locked -p stesura ui::<module>`), and workspace-wide gates run only in TASK-49 and TASK-50. A module whose consumer does not exist yet may carry `#[allow(dead_code)] // M6-TEMP`; TASK-39 removes every such marker and TASK-49 greps for it.
8. **Evidence rule.** Authored tests are distinguished from executed tests; no red or green result is reported unless observed. Xvfb runs and the application smoke do not establish Orca, IBus or real GNOME Wayland behaviour; latency figures from the development host are labelled as such. No task performs or claims MC-03 owner check 1.
9. **Publication rule.** Only TASK-52 pushes and opens a draft PR; no merge, no force push, no manual Flatpak dispatch, no branch-protection bypass. TASK-53 performs one bounded foreground watch per run and treats failed, cancelled, skipped or timed-out runs as not passed.
10. **Canon rule.** A UI-touching task that finds a case not covered by `docs/canon/ui-design-bible.md` flags it with a `<!-- CANON GAP: ... -->` comment and reports it to TASK-45.
11. Every user-visible string uses gettext (`tests/test_catalogs.py` must stay green); the core crate gains no GTK dependency.

---

## 6. Plan Changes

<!-- Append-only log. -->

- 2026-12-23 | TASK-20 | changed | The spec file scope puts `insert_scene_break`, `end_stanza` and `chapter_from_scene_break` in `editing_session/formatting.rs` with `document/format.rs`; they live in `editing_session/scene_commands.rs` and `document/scene.rs` so TASK-19 and TASK-20 have disjoint scopes and run in parallel | no LP-IMPACT
- 2026-12-23 | TASK-38 | added | New module `src/ui/enter_controller.rs` (wiring of the Enter gesture) so `manuscript_view.rs` and `edit_bridge.rs` keep one responsibility each (AGENTS.md 2.2); not in spec 4.1 | no LP-IMPACT
- 2026-12-23 | TASK-14 | changed | `edit_bridge` is split: the pure decision table and paste sanitising in `edit_bridge/decision.rs` (TASK-14, early) and the GTK wiring in `edit_bridge.rs` (TASK-34, after BookEditor); the spec lists one component | no LP-IMPACT
- 2026-12-23 | TASK-29, TASK-30 | changed | `buffer_render` is split into `buffer_render.rs` (fill, retag) and `buffer_render/apply.rs` (apply) and its functions take explicit parameters (buffer, applying guard cell, registry cell, theme) instead of `&BookEditor`, so they do not depend on TASK-33; spec 5.1.7 shows `&BookEditor` | no LP-IMPACT
- 2026-12-23 | TASK-15 | added | New pure module `src/ui/library_dir.rs` holds launch-option parsing and `--library-dir` validation; `main.rs` only calls it (TASK-39); not in spec 4.1 | no LP-IMPACT
- 2026-12-23 | TASK-03 | added | Smoke module registration (`continuous_editor`, `save_failure` stubs called from `smoke.rs`) done in wave 1 so TASK-40 and TASK-41 never edit `smoke.rs` | no LP-IMPACT
- 2026-12-23 | TASK-40 | assumed | Golden lines for S8 to S10 are proposed in the spec (OQ-M6-QA-02); implemented as golden lines, [ASSUMED] | no LP-IMPACT
- 2026-12-23 | TASK-18, TASK-46 | assumed | The root-crate counted test floor is the observed count at TASK-18 and the observed final count at TASK-46 (OQ-M6-23) | no LP-IMPACT
- 2026-12-23 | all | assumed | Agent assignment: `gnome-app-developer` (GTK UI), `rust-engineer` (core and non-UI logic), `test-writer-fixer` (pure test tasks), `infra-ops` (Flatpak, CI, git, PR), `ui-designer` (canon and documentation); no task uses `general-purpose`, so no residual-choice entry is needed. No help-update wave: spec section 6.3 absent | no LP-IMPACT
- 2026-12-23 | TASK-34 | changed | Spec FR-03 names `replace_projected`; the bridge uses `EditingSession::replace` per M6D-04 (same grouping path, O(log chapters) instead of O(book)) | no LP-IMPACT
