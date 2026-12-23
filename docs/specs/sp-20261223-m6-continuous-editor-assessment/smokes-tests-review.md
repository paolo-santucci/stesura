# Assessment: smokes, keyboard smoke, golden files and CI test floor (M6 pre-implementation)

Read-only review of `/home/stesura-dev/stesura-m6` at 22d4aa8. I ran nothing and wrote nothing. The caller persists this as `smokes-tests-review.md`.

**Summary.** The smoke layer is small and disciplined, but it is built for the single-chapter `GtkTextView` shell. It has three structural limits for M6:
- Nothing exercises the real input path: typing, Enter, formatting, Undo.
- Several smokes assert behaviour M6 will deliberately remove.
- The golden file is a four-line stdout contract that grows by one line per smoke.

## Critical (the M6 build breaks or silently loses coverage)

**C1. `failure.rs` pins the one-chapter refusal that M6 removes.**
- `src/ui/smoke/failure.rs:96-106`, `refuses_two_chapters`, asserts the status `"The current editor only supports one chapter. The book was not changed."` and `assert_not_entered`.
- `Library::save` refuses books with more than one chapter (CLAUDE.md). M6 moves the editor onto `EditingSession`, so this test must be replaced, not just edited.
- The `--smoke` run panics at `failure_smoke::run` before the golden diff.
- Fix: replace it with `opens_multi_chapter_book_as_one_surface`. It builds a two-chapter book with `append_chapter`, calls `open_book`, and asserts that the buffer text equals `Manuscript::project().text` (virtual separator included) and that the manuscript page is visible.
- Also drop the matching msgid from `po/*.pot` and `.po`. `tests/test_catalogs.py` fails on a stale or hardcoded string.

**C2. The main smoke asserts the old save model.**
- `src/ui/smoke.rs:32-45` uses `buffer.begin_user_action()`, `insert_at_cursor` and `end_user_action()`, then `assert!(state.flush())`.
- `flush()` returns `bool` (`editor_view.rs:147`) and calls `Library::save`.
- M5 made recording memory-only: `commit_projected_group` is followed by `flush_and_wait`, which `projected_group.rs:51-65` already shows.
- Once the editor uses `EditingSession` on a flush worker, this block gives either a false green (nothing durable yet) or a false red.
- Fix: make `state.flush()` return the session flush result. The smoke must assert disk bytes via `library.load(id)?.prose()` only after `flush_and_wait`. Keep the golden line unless the sentence changes, and update golden and CI together.

**C3. The input-path smokes need native undo disabled, and nothing proves it.**
- `editor_view.rs:68-71` creates the buffer with `set_enable_undo(true)`. `enter_book` toggles it off and on around `set_text` (`window.rs:~233`).
- With `EditingSession` owning the one chronological history (CLAUDE.md), GTK native undo must be off for the whole book surface. Otherwise Ctrl+Z runs two histories and diverges (M3 verdict context).
- No existing smoke covers this.
- Add a smoke assertion `!buffer.enables_undo()` after `enter_book`. Add a keyboard-smoke step that types and presses Ctrl+Z, and checks that the buffer matches `session.undo()` and that the report line `status` follows.
- Do not use `set_enable_undo(false)` as a toggle to hide `set_text` pollution: the `begin_irreversible_action`/`set_text` pair is the correct pattern here.

## Important

**I1. There is no real-input smoke. The two existing styles each miss half the path.**
- `--smoke` (`smoke.rs`, `projected_group.rs`) calls `buffer.insert*` inside a hand-written `begin/end_user_action`. This is synthetic: no IME or key controller, and no `Enter` through `GtkTextView`'s keybindings or `insert-at-cursor` class handler.
- `tests/keyboard_smoke.py` sends real X11 keys with `xdotool`, but only checks that `status unsaved/saved` and `focus` lines appear (`write_and_autosave`). It never checks buffer content or document structure.
- Recommended structure for M6:
  - In-process: a new `src/ui/smoke/continuous_editor.rs`. It emits signals through `buffer.emit_by_name("insert-text", ...)`, `delete_range` and `key-pressed` on the view's `EventControllerKey` (or `view.emit_by_name("insert-at-cursor")` / `"backspace"` / `"delete-from-cursor"`).
  - Out-of-process: a new `Line::Doc`/`Line::Text(len)` report kind in `keyboard.rs`. It carries a hash or length of the buffer. A read-only `--keyboard-smoke` hook is cleaner than parsing disk.
- Keep the per-key round-trip pattern `Keyboard.press(action, key, *expected)`, which already works.

**I2. The keyboard report channel has no content or structure line.**
- `keyboard.rs` `Line` has `Ready/Focus/FocusVisible/Page/Books/Status/Action`.
- M6 needs, at minimum:
  - `chapters N`: chapter count after Enter gestures.
  - `caret <offset>`: for selection and boundary Backspace/Delete.
  - `banner shown|hidden`: the save-failure banner.
  - `undo-depth N`.
- Add each as one more `Display` arm plus a row in `every_line_is_one_ascii_kind_and_value` (`keyboard.rs` tests). Values must stay untranslated and ASCII; that is the existing design rule.
- `FOCUS_NAMES` (`keyboard.rs:15`) needs the new widget names: `banner-retry`, `chapter-title`, `project-pane` and so on.

**I3. The isolated test library has two entry points that differ, and the hardcoded path is untestable.**
- `run()` (`window.rs:214`) always uses `glib::user_data_dir()/stesura-development/library`. It has no env override and no CLI flag.
- Isolation exists only via:
  - `--keyboard-smoke LIBRARY-DIR REPORT-FILE`. It refuses an existing directory (`main.rs:22`, `fs::create_dir`, `create_new`) and seeds Healthy and Interrupted books.
  - `tempfile::tempdir()` in `--smoke`.
- The M6 deliverable "isolated test library, release-profile bundle with install steps" (the owner check) needs a supported way to start the real, non-smoke app on a synthetic library. Today one would have to override `XDG_DATA_HOME`, which is untested.
- Fix: add a `--library-dir DIR` option (create-only, reuse the `symlink_metadata().is_err()` guard from `main.rs:23`), or document `XDG_DATA_HOME`. The first is better: the argument is testable by `ProcessTests` and shown in the usage string. Note the usage text is a translatable msgid, so the `.pot` changes.
- The seed in `keyboard.rs:121-130` is a single-chapter book. For M6, extend it with a multi-chapter seed so Enter gestures and chapter boundaries have something to start from.

**I4. The golden diff is a coarse, cumulative contract with two files and no ownership boundary.**
- `tests/golden/smoke-en.txt` (4 lines) and `smoke-en-fixture.txt` (5 lines). The fixture file equals the base plus the `Recovery UI smoke` line.
- Each new smoke prints a line, and every change is a two-file edit. CI diffs only stdout (`application.yml:136-146`).
- Behaviour that does not print is checked only by `assert!`, which panics. Panics are caught, but the diagnostic is poor and nothing survives a `--release` build with `debug-assertions` off.
- Use `assert!`/`assert_eq!` (not `debug_assert!`) in new smokes, as the existing ones do. Print exactly one line per new smoke, always after its assertions. Update both goldens in the same commit.
- Do not print counts or timings.
- Anti-pattern to avoid: printing from inside nested helpers, which the `failure.rs` header ("Prints nothing") avoids on purpose.

**I5. The counted-test floor covers only the core crate.**
- `application.yml:93-101` requires at least 873 core tests and zero ignored, and reads `$4`/`$8` of `test result:` lines.
- Static count: about 877 `#[test]` in `crates/stesura-core/src`. The floor is tight, with about 4 spare.
- The root crate (`src/`) has roughly 22 tests (`i18n 2`, `keyboard 2`, `locale_check 3`, `library_view 3`, `library_text 5`, `error_text 3`, `feature_actions 3`, `editor_view 1`) and no floor.
- Consequence: M6 UI logic tested in `src/ui` is not floor-protected. A deleted or `#[ignore]`d UI test is only noticed in the golden diff or the keyboard smoke.
- Fix: add a second counted step for the binary crate (`cargo test --locked -p stesura --no-default-features`), for example floor 22 plus the new count. Alternatively, put the testable M6 logic (Enter gestures, boundary rules) in `stesura-core` where the floor applies, and raise 873 in the same commit as the tests (each W-task PR). Do not raise it ahead of the tests.

**I6. Python unit tests of the keyboard smoke do not run in CI.**
- `tests/keyboard_smoke.py` has `ReportTests` and `ProcessTests`, with a docstring saying `python3 -m unittest discover -s tests -p keyboard_smoke.py`.
- A grep of `.github/workflows/*.yml` finds `unittest` only in the spike workflows, not in `application.yml`.
- So new waiting, parsing and budget logic added for M6 would have no CI-run unit test.
- Fix: add a step `python3 -I -m unittest discover -s tests -p keyboard_smoke.py`. This needs no display.

**I7. Growth risk for `keyboard_smoke.py` and the 60 s budget.**
- The file is 410 lines. The run is `recovery_steps`, `create_and_open_steps`, `fixture_steps`, `retry_steps`, in order, and `retry_steps` must stay last because the app refuses to leave the book (`keyboard_smoke.py:223`).
- `BUDGET = 60.0` (NFR-09) and `xdotool type --delay 30` is about 33 characters per second. Typing a multi-chapter script burns the budget.
- Use short strings and one `Return` per chapter boundary. Keep the new editor steps before `retry_steps`, and put the save-failure/banner step in its place, since it also ends in a stuck state.
- Both CI runs (default and `--features fixture`) pay the cost, so the total is about double.

## Suggestions

**S1. `projected_group.rs` is a probe, not the live editor.**
- Its header says so ("Native signal integration probe ... not the live editor").
- When `ui/projected_action.rs` is wired into the live view, this smoke should either shrink to the offset-conversion cases (`È🌱`, `漢é`), which are valuable and Unicode-specific, or be rewired to drive the live view's buffer. Keep its three golden lines until then. Do not delete the Unicode offset assertions.

**S2. `smoke.rs` is a single long function** (about 35 lines, mixed creation, editing and persistence).
- Per `clean-code` and AGENTS 2.3, split only by distinct responsibilities. Reasonable cut: `smoke()` keeps the setup and calls one `continuous_editor::run(&state)` per scenario. Avoid single-use wrapper helpers around `create_book`/`open_book`.

**S3. The fixture feature gates three places** (`recovery.rs`, `failure.rs`, `keyboard.rs` `enable_features`). New M6 smokes that need a staged failure (save refusal for the banner) should reuse `write_text_intent` (`failure.rs:153`, already `pub(super)`) and the external-change recipe in `keeps_text_on_external_change` (`failure.rs:58`). They need no new feature flag.

**S4. Xvfb limits.** `keyboard_smoke.py` states X11 only: no Wayland, no Orca (AGENTS.md section 5). MC-01/MC-03 acceptance (owner check) must not be claimed from these smokes. Keep that wording in `DEVELOPMENT.md`.

**S5. Golden and catalogs.** `tests/test_catalogs.py:27` excludes only `i18n.rs` and `locale_check.rs`. Banner and title strings in new smokes must be reached through `gettext` or be author content in an allow-listed `set_text` receiver (`test_catalogs.py:40`). Check this before adding smoke input strings.

## What was done well
- The keyboard smoke has a good design: a closed report vocabulary (`Line`), an unlocalized ASCII wire format, a create-only library directory (EC-33), `C.UTF-8` to pin the msgids, and a clock- and sleep-injectable `Report`. M6 can extend it without redesign.
- `--smoke` is hermetic (`tempfile`, NON_UNIQUE app id), prints one line per scenario, and runs once with and once without the fixture feature. This is strong failure-path coverage (`failure.rs`: external change, missing file, corrupt journal, recovery).
- `projected_group.rs` pins Unicode scalar offsets, divergence rejection and backwards selection with non-BMP text. This is the right fixture class for the continuous surface.

## Verdict
APPROVE WITH NOTES for starting M6. C1-C3 are mandatory tasks inside it, not blockers to begin. Reflection and lessons are proposed at the end; nothing was persisted.

## Spec Inputs

**Components and files affected**
- `src/ui/smoke.rs`, `src/ui/smoke/failure.rs` (C1), `src/ui/smoke/keyboard.rs`, `src/ui/smoke/projected_group.rs` (S1)
- New: `src/ui/smoke/continuous_editor.rs`
- `tests/keyboard_smoke.py`, `tests/golden/smoke-en.txt`, `tests/golden/smoke-en-fixture.txt`
- `src/main.rs` (usage string and a `--library-dir` option), `src/ui/window.rs:214` (library path), `.github/workflows/application.yml` (floor, unit-test step), `po/*`

**Patterns to follow**
- One golden line per scenario, printed after `assert!`s.
- Report vocabulary extended through `Line` plus its table test.
- Create-only library directories (EC-33), `write_text_intent`, and `flush_and_wait` before reading disk.
- Unicode fixtures (`È🌱`, `漢é`). Bounded xdotool typing.

**Anti-patterns**
- `buffer.begin/end_user_action` as a stand-in for typing in the primary smoke.
- Native undo left enabled.
- `debug_assert!` in smokes.
- Printing counts or timings.
- Raising the floor before the tests exist.
- Leaving new report names out of `FOCUS_NAMES`.
- Claiming Orca or Wayland results from Xvfb.

**Integration constraints**
- `flush()` must report session flush results (C2).
- Test library isolation must be one supported route (I3).
- Keyboard budget is 60 s, run twice (I7).
- `retry_steps` must stay last.
- CI paths: `tests/**` and `src/**` trigger `application.yml`; docs-only changes do not, so a "green" doc PR proves nothing.

**Tech debt that blocks**
- The `refuses_two_chapters` pin and its msgid (C1).
- A `bool`-valued `flush()` (C2).
- Native undo enabled in `manuscript_view()` (C3).
- No library override flag (I3).
- Unit tests of the keyboard script not run in CI (I6).

**Test coverage baseline**
- Core: about 877 `#[test]`, CI floor 873, ignored 0.
- Root crate: about 22 unit tests, no floor.
- Smokes: 4 golden lines (5 with the fixture feature) plus the Italian locale check.
- Keyboard smoke: 4 step groups, budget 60 s.
- No existing test drives real text input into a book buffer, checks buffer content against the session, or covers Undo from the keyboard.

## Proposed lessons (not persisted; read-only agent, caller to write)
1. When reviewing M-series GTK work, check which smokes pin removed behaviour (for example `refuses_two_chapters`) before the spec, because they fail the whole `--smoke` run, not just one test.
2. The counted floor in `application.yml` covers only `stesura-core`; a UI-heavy milestone needs its own floor for the root crate.