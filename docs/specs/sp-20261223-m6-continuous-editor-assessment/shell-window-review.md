**Shell and window review for M6 (read-only, worktree `/home/stesura-dev/stesura-m6` at 22d4aa8)**

**Summary.** The shell is a single-chapter slice of about 1,350 lines (window, shelf, editor, text modules) plus about 1,100 lines of smoke code. It is clean and well covered for what it does, but it has no connection to `EditingSession`, `Manuscript`, `FlushState` or any of the M5 outputs. M6 is therefore a rewrite of `editor_view.rs` and `window.rs`, not an extension. The panes, banner, sheet theme and header zones from the bible (§4, §6.1, §6.3, §6.8) do not exist. Several shell conventions are good and should carry over: the gettext and msgid discipline, the exhaustive error mapping, and the `Workspace` weak-reference pattern. Some conventions would be harmful if carried over unchanged. Verdict: no defects in the current code. Four items below are tech debt that blocks M6.

I read the shell files in full, the bible sections named above, and the public surface of `editing_session`. I did not run tests or builds; this is a static review.

## Critical (blocks the design, must be settled in the spec)

**C1. The editor is bound to the pre-M5 save path.** `editor_view.rs` 101-173, `window.rs` 22-39.
- `Workspace.current` is a `RefCell<Option<OpenedBook>>`, and `flush()` writes the whole buffer text through `library.save(book, &text)`. That call refuses multi-chapter books with `Error::MultiChapterUnsupported`.
- The GTK `TextBuffer` keeps its own undo (`set_enable_undo(true)`). It does not use `EditingSession::undo`, `redo` or `can_undo`.
- The autosave runs on the GTK main thread with an 800 ms debounce. M5 provides an owned flush worker and `flush_state()`.
- Fix for the spec: replace `current` with an `Option<EditingSession>` owned by `Workspace`.
  - Set GTK `enable_undo(false)` and route Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y to `session.undo()` and `session.redo()`.
  - Turn the returned `HistoryStep` or `ChangeReport` into buffer edits.
  - Remove `AUTOSAVE_DELAY`, `pending: RefCell<Option<SourceId>>`, `schedule()` and the `flush()` that returns `bool`, or demote them to a thin adapter over the worker.
  - Decide explicitly who owns the 800 ms cadence. The core already has `flush_schedule.rs` and a `Clock`, and two debounces must not coexist.
- `window.rs:99-106` (close request) and `shelf()` 42-54 both depend on `flush()` returning a bool. With a worker the close and shelf paths become asynchronous. The spec must say what close does while a flush is running or failed (block, offer a copy, or discard).

**C2. The save-failure UX is a status label plus a retry button, not the persistent banner required by §6.8 and UX-08.** `editor_view.rs` 40-47, 164-171.
- Today the failure text goes into the footer label as `Not saved: {reason}`, with the `retry` button beside it. There is no `AdwBanner`, no "Show details", and the label is not a live region.
- `message()` maps `stesura_core::Error` only. M5 produces `SessionError` and `StorageFailure` with its classified outcomes (`NothingWritten`, `Unrecoverable`, recovered, `requires_reopen`). There is no UI wording for the `StorageFailure` classes, for `BoundaryRefusal` (the cross-chapter Backspace and Delete outcome), or for `Reconcile`/`ChapterConflict`.
- Fix: add `failure_text.rs` modelled on `error_text.rs` (variant-only wording, no wildcard arm, no path or OS text), and a banner module.
  - `AdwBanner` has a button label and an `action-name`, but it has no "Show details" content.
  - Decide whether details go in an `AdwAlertDialog` or a popover, and what they may show without leaking OS text. The existing test forbids `/`, `\` and `.toml` in messages; keep that rule for details.
- "Persistent until resolved" must be driven from `FlushState` (Clean clears it, Failed shows it) and not from one call result. A banner that depends on one return value is wrong once the flush runs on a worker.
- `error_text::message` for `ReopenRequired` says "Copy your unsaved text and reopen the book". M6 must make that possible, for example a Copy-all action and a Reopen action. The current UI has neither.

**C3. Window layout is a two-page `GtkStack` with a hand-built footer, which cannot hold the bible §6.1 layout.** `window.rs` 57-142.
- The bible calls for `AdwHeaderBar` → `AdwOverlaySplitView` (BOOK pane, content, MARGIN or LOOSE CARDS pane), an `AdwViewSwitcher`, Back and pane toggles in the header, corner status labels, and F9, Shift+F9, F6 and Ctrl+Page Up/Down.
- Today the header contains only an `AdwWindowTitle`, and Back is a footer button (`library-button`, mnemonic `_Library`) that the keyboard smoke and `tests/keyboard_smoke.py` probably address by widget name.
- Scope question for the spec: which parts of §6.1 does M6 build (FR-12 and FR-14..21 and FR-30 only)? Panes need a decision (see "Project window and panes" in the spec inputs).
- Note that `window.rs` hard-codes `default_width(1000)` and a 720 px editor clamp. `breakpoint.narrow` is 720 sp and `breakpoint.compact` is 600 sp, so use `adw::Breakpoint`; the clamp already conflicts with `page.width` (720 / 900 / 1080).

## Important

**I1. Style tokens do not follow the bible.** `style.rs` 6-16, `editor_view.rs` 69-87.
- The only CSS is `textview.manuscript { font-family: serif; font-size: 18px; }`. The bible gives body size 17 px (range 8-22), Gelasio, line-height 1.75, indent 2 em, and a sheet, desk, ink and ornament palette (§4.1, §4.3, §4.4). Margins are hard-coded as 44, 36 and 10 px, not `page.pad-x` 72, `pad-top` 70 and `pad-bottom` 90.
- No `.page-surface` class, no Paper, Night or Light profile, and no `PageTheme` struct. §9 says the page tokens live in one stylesheet and "the Rust paginated widget reads the same values from a shared `PageTheme`". M6 needs to decide the stylesheet location, the `PageTheme` owner, and whether fonts (Gelasio) are bundled (§10.1 is open, and no licence check is done yet).
- The bible's §9 CI rule says chrome CSS rejects colour literals, but I found no such check among the Python tests. Page CSS may use the listed `--page-*` values only.
- Fix: put the page tokens in a stylesheet loaded from `style.rs` (a `const &str` or a GResource) with the `--page-*` variables scoped to `.page-surface`. Keep chrome CSS to layout. Add a test that lists the declared colour literals and fails on any that is not in the bible.
- The `chapter-head` token (1.6 em, `page.ink-muted`, centred) cannot be done in `GtkTextView` with a CSS selector alone. It needs `GtkTextTag` properties set from code and kept in sync with the model. The spec should state which tokens become text tags (chapter head, scene break, indent) and that `GtkTextTag` has no CSS.

**I2. Chapter identity in one `GtkTextView` is unresolved.** `editor_view.rs`.
- One buffer for the whole book means chapter sheets, titles and the virtual newline between chapters (core: edits may not remove it) must be represented by tags and marks, with the title as a non-editable or guarded region. Nothing in the current shell supports this. It needs a decision on `insert_text` and `delete_range` interception (`connect_insert_text` and `connect_delete_range` handlers that veto and replace). The existing `projected_action.rs` is the closest pattern: it collects user-action signals into a `ProjectedGroup` and refuses divergence. It is smoke-only today, with no `Display` wording, which the file says itself ("no variant has a translated message").
- Its `ActionError` has no `Rejected` text for the user, so each variant needs wording before the adapter reaches the UI. Plan for the same no-wildcard test as `error_text`.
- Offsets: GTK offsets are character offsets, and the core counts Unicode scalar values. They agree, but GTK's `i32` limits must be handled (`OffsetOutOfRange` exists in `projected_action.rs`; reuse it).

**I3. `Workspace` is accumulating responsibilities.** `window.rs` 22-39.
- It is already a god-struct: library, current book, timer, stack, title, recovery id, shelf widgets, editor widgets, registry and library state. `impl Workspace` blocks are spread over three files (`window.rs`, `library_view.rs`, `editor_view.rs`), so the invariants have no single owner.
- M6 adds the session, worker handle, banner, panes, chapter model and focus state. Adding to this struct will go past the 500 cyclomatic limit of AGENTS.md §2.6 over the next files.
- Fix: introduce an `EditorSession` (or similar) module that owns the `EditingSession` and the buffer synchronisation, with `Workspace` holding one handle to it. This follows the AGENTS.md rule "a new job gets a new module". Keep the weak-reference closure pattern.
- `library_state_error` is `#[allow(dead_code)]` with the comment "the error banner arrives with a later milestone". M6 is that milestone; the banner built for C2 must also read it, or the spec must state why not. Remove the allow either way.

**I4. Hard-coded shell strings still outside gettext.** `window.rs` 62, 136, 236 and `main.rs` 27.
- `"Stesura"` titles are literal, which is fine for a brand name, and `test_catalogs.py` passes today. Still, `.title("Stesura")` is set twice, plus `set_title("Stesura")` in `shelf()`. M6 changes the title and subtitle composition (book title, chapter and word count in the header below `breakpoint.compact`). Centralise it in one function so the four sites do not drift.
- `i18n.rs` `I18nError::Display` is deliberately English-only and printed to stderr. Do not extend this to anything the user sees; `main.rs:27` correctly uses `gettext`.

**I5. Feature registry actions are fixture-only; M6 will add the first real actions.** `feature_actions.rs`.
- `FeatureAction` has only `#[cfg(feature = "fixture")]` variants, and the test `every_offered_action_has_a_handler` is stated as vacuous without optional features. Core formatting (FR-17..21) is not an optional feature, so it should not go through the registry at all. Use plain `gio::SimpleAction`s in a separate shell action module and add them to `SHELL_ACCELERATORS`. Otherwise Ctrl+B and Ctrl+I would be missed by `validate(descriptors, SHELL_ACCELERATORS)`, which exists to catch accelerator clashes.
- `SHELL_ACCELERATORS` today holds only `<Alt>Left`. The bible reserves F9, Shift+F9, F6, Ctrl+1..4, Ctrl+Page Up/Down, Ctrl+J and Ctrl+L, and says Alt shortcuts are HIG-reserved (the `<Alt>Left` entry is itself in tension with that note; flag it to the owner). The spec should list every accelerator M6 claims and add it to this constant, with a test.
- The `FeatureAction::activate` path calls `report(Line::Action(..))`, the keyboard smoke protocol. Keep keyboard-smoke reporting out of production handlers: `window.rs:205` does this too (`report(Line::Action("library"))` in the library action). Check that `report` is a no-op when the smoke is not active, and keep it from becoming the pattern for real actions.
- `register` says a caller that changes states must remove and re-register. M6 does not change feature states, so no work is needed; do not add a toggle path without that.

## Suggestion

**S1.** `library_view.rs` 123-179: `refresh_library` is about 55 lines and mixes the listing, row building and damaged rows. It zips `listing.damaged` with `kinds.iter().skip(books.len())` only to satisfy the `row_kinds` decision, and `RowKind::Damaged` is unreachable in the first loop (the `(RowKind::Open | RowKind::Damaged)` arm). It is not blocking; split it if M6 touches it.

**S2.** `editor_view.rs` 120-126: the word count is `prose.split_whitespace().count()` over the whole book on every save. The bible asks for "words today, total, save state" and chapter word counts in the BOOK pane. For a long book per-keystroke counting is O(n); use `ChangeReport` deltas or the manuscript's per-chapter counts. Spec decision needed, with a measurement in MC-03.

**S3.** `i18n::init` binds the catalogue under `<exe dir>/../share/locale`. The release-profile bundle for owner check 1 must install `.mo` files there. Check `data/install.sh` for it, because `.mo` files are never committed.

## Tests and verification baseline

- UI unit tests: 22 `#[test]` functions across the shell (`editor_view` 1, `error_text` 3, `feature_actions` 3, `i18n` 2, `library_text` 5, `library_view` 3, `smoke/keyboard` 2, `smoke/locale_check` 3). Everything else is covered only by the `--smoke` run.
- Not covered by any unit test or smoke: `window.rs` (0 tests: close request, shelf, `build_window`), `style.rs`, `projected_action.rs` (smoke only), `Workspace::flush` failure paths in the GTK layer (`smoke/failure.rs` exists with 372 lines and 0 `#[test]`, so it runs only under `--smoke`).
- `tests/golden/smoke-en.txt` has 4 lines and is diffed in CI. Each new smoke line is a golden change, and `smoke-en-fixture.txt` has a second copy; update both together.
- `test_catalogs.py` scans `src/**/*.rs` tokens for user-visible literals in text sinks, and it checks context (`pgettext`), placeholder parity, plural forms and fuzzy or untranslated entries in `po/it.po` and `po/en.po`. Every new M6 string needs both catalogues and a `sh po/update-pot.sh` run (needs GNU gettext). `pgettext` is required where one msgid has two roles (the test `test_two_roles_without_context_fails` shows it).
- Nothing tests the layout, breakpoints, banner states or focus order. The only accessibility evidence is `tests/keyboard_smoke.py` under Xvfb, which AGENTS.md §5 says is not Orca evidence. MC-03 owner check 1 stays open, as stated in the task.

## What was done well

- `error_text.rs` and `library_text.rs` choose wording from the variant alone with no wildcard arm and no `Display` text. The tests also assert that no path, `.toml` or OS text appears. This is exactly the right base for the new failure and boundary wording.
- Closures consistently hold `Rc::downgrade(state)`, so there are no widget and workspace reference cycles, and the pure decision functions (`row_kinds`, `is_empty_library`, `word_count_status`, `language_tag`) are tested without a display.
- The core stays GTK-free, the single i18n entry point is documented including its `unsafe setlocale` safety argument, and plural and placeholder handling in catalogues is enforced by CI.

**Verdict: APPROVE WITH NOTES** for the existing code. C1 to C3 are blockers for the M6 design, not defects in what exists.

## Spec Inputs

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