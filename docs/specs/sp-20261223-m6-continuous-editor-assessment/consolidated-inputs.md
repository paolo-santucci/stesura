# Consolidated assessment inputs: M6 continuous editor

Base: main 22d4aa8, worktree ../stesura-m6. Per-module reports in this directory.

Cross-module concerns:
- Workspace in the shell still holds OpenedBook, library.save and native GtkTextBuffer undo: the editor needs a rewrite on EditingSession, not an extension.
- Save-failure banner must be driven from FlushState (worker flush), not from a call return value.
- projected_action adapter cannot veto edits (no stop_signal_emission); single-replacement edits should use replace_projected, not one ProjectedGroup per keystroke.
- smoke refuses_two_chapters pins the old one-chapter behaviour (and its msgid must leave the po catalogs).
- Counted CI floor covers only stesura-core; root crate has no floor; keyboard_smoke.py unit tests not run in application.yml.
- Spike code must be copied into src/ (spike CI is path-filtered); beware add_tick_callback keeping the frame clock busy (AT-SPI).
- Packaging: build-profile/CI changes are paired edits with tests/test_flatpak.py and tests/test_packaging.py (mutation tests).

## editor-view

**Components and files affected**
- Rewrite: `src/ui/editor_view.rs`, `src/ui/window.rs` (`Workspace`, `connect_editor`, `shelf`, `close_request`), `src/ui/library_view.rs` (`create_book`, `open_book`), `src/ui/projected_action.rs`.
- New, probably: `src/ui/manuscript_buffer.rs` (session binding, span map, pump, guard) and an error and status text module for `StorageFailure` and `FlushState`.
- Smoke: `src/ui/smoke.rs`, `smoke/failure.rs`, `smoke/recovery.rs`, `smoke/keyboard.rs`, `smoke/projected_group.rs`, `tests/golden/smoke-en.txt`, `tests/keyboard_smoke.py`.
- Core, only if the spec needs it: an incremental projection update, or a span-shift helper driven by `ChangeReport`.
- `po/` catalogs.

**Patterns to follow**
- A staged group validated against the buffer; `Weak<Workspace>` in closures.
- Selection snapshot restore.
- `report(Line::...)` as the observable seam for smoke tests.
- The injectable clock.
- A pure decision function, tested without GTK.
- Rustdoc with `# Errors`.
- The `{placeholder}` plus `pgettext` pattern for strings.

**Anti-patterns**
- Holding a `RefCell` borrow across I/O or buffer writes.
- Native GTK undo alongside the session history.
- `connect_changed` as the dirty signal.
- Committing one `ProjectedGroup` per keystroke.
- A full-buffer compare on every signal.
- Enabling or disabling undo around `set_text`.
- `#[allow(dead_code)]` for a banner that should now exist.
- Keeping `OpenedBook` in the UI.

**Integration constraints**
- `EditingSession` is the sole owner of the book (it moves to the worker). The UI keeps only the id.
- Every buffer mutation outside a user action needs the applying guard.
- Deadlines come from `next_flush_deadline` and must be re-armed after every state-changing call.
- Blocking `flush_and_wait` only at close, library return and structural barriers.
- No automatic retry after `ExternalChange` or `Unrecoverable`. The UI must offer `reconcile`, `retry_recovery` and `close`.
- Offsets are Unicode scalars (the same as `GtkTextIter`). The chapter separator is virtual and the view must not delete it. A boundary deletion goes to `join_at_boundary`.
- `commit_projected_group` ignores the `source` argument.

**Tech debt that blocks**
- C1 (no veto or rollback), C2 (grouping versus ProjectedGroup), C3 (O(book) per keystroke), C4 (no incremental span model) and I6 (the Workspace god struct).
- Open questions for the caller:
  - Is `<Primary>y` wanted?
  - How should a book with non-plain chapters open?
  - How are chapter titles edited: inline in the buffer or in a separate widget?
  - What is the cap on `flush_and_wait` blocking time?

**Test coverage baseline**
- One UI unit test. Smoke covers three single-chapter adapter scenarios and the old flush and failure paths. None cover multi-chapter edits, paste or cut, IME, Undo and Redo through the UI, the pump or rollback.
- The Rust core has broad unit tests, not counted by me. No tests were run for this review.

### Review caveats and proposed lessons (for the caller to persist)

- I read the evolving-agent skill but could not run its BOOT helper or persist anything. I saw only the truncated lesson preview.
- Proposed lesson for `code-reviewer`: "When reviewing a GTK adapter that records edits in `insert-text` or `delete-range` handlers, check whether it can veto the edit with `stop_signal_emission_by_name`. A detect-after design cannot enforce a protected range, because GTK has already changed the buffer."
- Proposed lesson for `code-reviewer`: "When a model API offers both a per-edit path and a staged-group path, check whether the staged path closes the typing group. Using it per keystroke destroys coalescing."

Report path for the caller to write: `/home/stesura-dev/stesura/docs/specs/sp-20261223-m6-continuous-editor-assessment/editor-view-review.md`

**Verdict:** assessment only, with no merge verdict. C1 to C4 must be decided in the spec before implementation.

## shell-window

**Components and files affected**
- Rewrite: `src/ui/editor_view.rs` (buffer, session wiring, undo routing, status), `src/ui/window.rs` (layout, close path, header, panes, `Workspace` fields).
- Extend: `src/ui/style.rs` (page-token stylesheet), `src/ui/error_text.rs` (or sibling `failure_text.rs`) for `SessionError`, `StorageFailure`, `BoundaryRefusal`, `ChapterConflict`; `src/ui/library_view.rs` (`open_book` and `create_book` currently call `enter_book`/`library.load`, which must become `EditingSession::open`; `has_pending_save` and recovery stay); `src/ui/feature_actions.rs` and `SHELL_ACCELERATORS` (new accelerators).
- New modules (AGENTS.md §2.2): session/buffer sync, save banner, chapter model (tags and marks), panes, shell actions for formatting.
- `src/ui/projected_action.rs` moves from smoke-only to production and needs user wording; `src/ui/smoke/*` and `tests/golden/*`, `tests/keyboard_smoke.py`, `po/*`, `data/install.sh`, `docs/canon/ui-design-bible.md` (reconcile §6.4 and §10.5 drop-cap gap).
- Untouched: `main.rs`, `ui.rs` (only new `mod` lines), `i18n.rs` (no change).

**Patterns to follow**
- Variant-only wording with no wildcard arm and a "no developer text" test; `Rc::downgrade` closures; pure, display-free decision functions with unit tests; `pgettext` context for ambiguous msgids; `{placeholder}` replace; one module per responsibility; `report(Line::..)` only for smoke protocol lines.
- Anti-patterns: any GTK type in `stesura-core`; helpers that hide lock or ownership (AGENTS.md §2.3); a second debounce beside `flush_schedule.rs`; GTK native undo beside session history; colour literals in chrome CSS; formatting via the feature registry; adding fields to `Workspace` instead of a new owner; user-visible strings without catalogue entries.

**Integration constraints**
- The GTK main thread owns widgets only; the session moves to one flush worker (M5D decision), so UI to session calls must be message-based or go through the session's own API. State the threading contract before any code.
- GTK buffer offsets are Unicode scalars, which agree with the core, but go through `i32`, so reuse the `OffsetOutOfRange` guard.
- Banner state derives from `FlushState`, not from one return value; Copy and Reopen actions are required by the `ReopenRequired` text.
- `adw` is feature `v1_9` and `gtk` is `v4_22`: `AdwBanner`, `AdwOverlaySplitView`, `AdwBreakpoint` and `AdwAlertDialog` are available; check that the Flatpak runtime has libadwaita 1.9.
- The application ID, the `stesura-development` data directory and the isolated test library must stay separate from real user data.

**Tech debt that blocks**
1. `Workspace` god-struct and scattered `impl` blocks (I3).
2. `OpenedBook` plus `library.save` path with its `MultiChapterUnsupported` refusal (C1).
3. No banner or live-region abstraction, and `library_state_error` kept `#[allow(dead_code)]` (C2, I3).
4. No page-token stylesheet or `PageTheme` (I1); the Gelasio licence check (§10.1) is open.
5. `projected_action.rs` has no user wording and no tests beyond the smoke.
6. Open owner questions: the `<Alt>Left` accelerator versus the HIG note; the pane scope for M6; the `OQ-01/02` cross-chapter Backspace and Delete outcome wording.

**Test coverage baseline**
- 22 shell unit tests, all for pure helpers; 0 in `window.rs`, `style.rs`, `projected_action.rs`; smoke covers 4 golden lines plus the keyboard smoke and the Italian smoke. No test of layout, banner, panes, focus order or breakpoints.
- Gates to run before M6 close, as AGENTS.md §5: `cargo test --locked -p stesura-core`, `cargo test --locked --workspace` (with and without `--all-features`), clippy with `-D warnings`, `cargo fmt --all -- --check`, the smoke and Italian smoke under xvfb, the four Python contract tests. I have not run any of these.

**Reflection (proposed lesson for the caller to persist; I cannot write):** "When assessing the Stesura GTK shell for a feature that adds a core session, check first whether `Workspace` still holds `OpenedBook` and the native buffer undo, because the editor then needs a rewrite and not an extension, and the failure banner must be driven by `FlushState`." Severity: important. The assessment output path is `/home/stesura-dev/stesura/docs/specs/sp-20261223-m6-continuous-editor-assessment/shell-window-review.md`, to be written by the caller.

## smokes-tests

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

## spikes-canon

**Components and files affected**
- Replace `src/ui/editor_view.rs` (autosave, `Library::save`, footer status and Retry). Adapt `src/ui/window.rs` (session in place of `OpenedBook`; BOOK/MARGIN panes, header, `AdwBanner`). `src/ui/smoke/*`, `tests/golden/smoke-en.txt` and catalogs (`po/`) follow the string changes.
- New GTK modules (suggested, one responsibility each): a chapter-sheet view (below-text layer, margins), a chapter registry keyed by `Uuid`, title overlays, an edit bridge (GTK signals to `EditingSession`), `apply_report`, a banner and failure presenter, and a `PageTheme` module.
- Lift into the app, not as a path dependency on the spike: `sheet_geometry.rs` and its tests.
- Core: no change is needed for rendering. `ChangeReport` and `HistoryStep` may need a way to get the replacement text without re-reading the manuscript, to be decided.
- Docs: bible §6.4 empty-chapter row (I5), §6.8 refused-merge pattern, `DEVELOPMENT.md` M6 checkpoint.

**Patterns to follow**
- The `applying` flag checked first, no borrow held across a buffer mutation, user-action grouping for multi-piece edits.
- Left-gravity marks per chapter, located by `Uuid`. `line_at_y` for the visible chapter. `iter_location` for line extents. The `paste_clipboard` override.
- Event-driven layout, a single application stylesheet, `PageTheme` shared with the drawing code.
- AGENTS §2.4: keep guard scope visible; GTK objects stay on the main thread; the session is the only owner of the book.

**Anti-patterns**
- Tick callbacks that never stop (C1). Index-keyed parallel vectors (C2). A private `Manuscript` mirror (I1). `CssProvider` per instance, hex literals in Rust and CSS (I6, I7). `expect` on UI paths. Copying spike checks or fixtures into the product.
- Do not try drop cap, typewriter scrolling or focus mode in M6 unless the plan lists them.

**Integration constraints**
- Main-thread session handle, so GTK needs a timer that follows `next_flush_deadline` and a close path that calls `flush_and_wait` (a blocking call, so decide where it may run).
- Edits arrive inside buffer signal handlers, so structural commands (boundary join, delete chapter) must run after the emission.
- Save-failure state comes from `flush_state()` and `SessionError`; `StorageFailure::Display` carries no path (OQ-M5-31).
- Bible: sheet geometry §4.4, empty chapter and top spacing §6.4, banner §6.8, panes and F9 §6.1/§6.3, accessibility §8 (200 % text scale, high contrast, Orca).

**Blocking tech debt**
- Stale `#![allow(dead_code)]` in the session modules, no GTK-free `apply_report`, no production GTK test harness, unconfirmed M5 assumptions (OQ-M5-24/26/27/29), and the spike CI not covering core changes.

**Test coverage baseline**
- Core 873 counted tests (local, M5 checkpoint). GTK: golden smoke, keyboard smoke and catalog checks only. Spike criteria A-SCROLL through A-ORCA-ATSPI passed in CI on eba5c14 against the spike's mirror, not the session. IBus, production Orca, Wayland, 200 % scale, Night/Light/high contrast: no evidence. MC-03 owner check 1 stays open and needs recorded versions.

**Lessons for the caller to persist (I cannot write memory):**
- When reviewing a GTK spike for reuse, grep for `add_tick_callback` before trusting its a11y verdict, because a permanent tick keeps the frame clock busy and may hide the widget from AT-SPI.
- When a spike carries a parallel index-keyed list per concern (marks, labels, guard copy), assess whether structural edits can re-sync it; static fixtures hide the problem.
- Spike workflows filtered to `spikes/**` do not run on core changes, so a lifted spike can bit-rot.

## packaging-ci

**Components and files affected**
- `flatpak/io.github.paolo_santucci.Stesura.json`: switch to `--release`, install from `target/release`.
- `Cargo.toml`: explicit `[profile.release]`.
- `tests/test_flatpak.py`: update the pinned build commands, `test_offline_locked_build` and `test_build_commands_are_pinned`.
- `.github/workflows/flatpak.yml`: bundle step wording, optional contract for the artifact name.
- `.github/workflows/application.yml`: new save-failure smoke step, possible release build step, and the filter regex if new paths are added.
- `tests/test_packaging.py`: new gate constants and mutation tests, `CORE_TEST_FLOOR` if core tests change.
- `tests/golden/smoke-en.txt` and `smoke-en-fixture.txt`: regenerate if the smoke output changes.
- `src/ui/window.rs` `run()`: the library override (C2).
- `README.md` L41 and L63, and DEVELOPMENT.md: install steps and the "development, not release" wording.
- Possibly CLAUDE.md and AGENTS.md, if the artifact name changes.

**Patterns to follow**
- Contract tests that read the real file and have mutation tests that must be rejected.
- Exact-string pins for manifest build commands.
- Fixture-gated fault injection in `application.yml`, never in the Flatpak.
- A synthetic, deterministic library, and a staged install prefix.
- Update docs in the same commit as the code (AGENTS.md section 2.1).

**Anti-patterns to avoid**
- Weakening `test_build_commands_are_pinned` instead of updating it.
- Marking the release-profile bundle as a release.
- Adding `--features` to the Flatpak build.
- Hard-coding another path in the UI instead of a validated override.
- Raising the CI test floor without matching `CORE_TEST_FLOOR`.
- Claiming Flatpak results without a run on the exact SHA. Dispatch is not authorized.

**Integration constraints**
- The Flatpak workflow triggers on every PR, so opening the draft PR starts it automatically.
- The app ID is shared with any future stable build, so the data-directory separation rule stays.
- `flatpak-builder` cannot run on the dev host, so release-bundle verification is CI-only.
- The owner check needs real GNOME Wayland and Orca. Xvfb or the application smoke does not establish that.

**Tech debt that blocks**
- No release profile and no release build in any workflow (C1, I1).
- No library override (C2).
- The core floor skip when `$SCRATCH` is unset (I4).
- Different runner images (I5).

**Test coverage baseline**
- Packaging, Flatpak and workflow contracts are covered: identity, permissions, runtime 50, the four build commands, the staged install, and the workflow gates with mutation tests.
- Not covered: the bundle and checksum step, the artifact name, install documentation, a release build, and the library path or override.
- Core tests: floor 873 (static `#[test]` count 877), `ignored == 0`, Pandoc oracle guard.
- Smokes: `--smoke` golden (4 lines), fixture golden (5 lines), Italian smoke, keyboard smoke (60 s budget), and the Flatpak sandbox smokes (English and Italian).

## Memory reflection (proposed lesson, not persisted)

When reviewing Stesura packaging, check `tests/test_flatpak.py` and `tests/test_packaging.py` first. They pin exact manifest and workflow strings, so any build-profile or CI-step change is a paired code-and-test edit, and a missing mutation test is the usual gap.
