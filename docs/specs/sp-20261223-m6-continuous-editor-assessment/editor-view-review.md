## Editor view and projected-action review for M6

Static review of the worktree `/home/stesura-dev/stesura-m6` at 22d4aa8. I ran no builds or tests. Nothing was edited. A line number is a line in the file named in that finding.

**Summary.** The live editor is still the pre-M5 single-chapter design. `Workspace.current: RefCell<Option<OpenedBook>>`, `Library::save` and GTK native undo carry the whole save path, and `EditingSession` is not referenced from `src/ui/` outside `smoke/projected_group.rs`. The M5 core has what M6 needs: the change report, the flush pump, `join_at_boundary`, the failure classes and reconcile. The `projected_action` adapter can detect that the buffer and the model diverged, but it cannot prevent it or repair it. Binding the book to the session is mostly a rewrite of `editor_view.rs`, plus a new GTK-side module that owns the buffer-to-session sync.

### Critical (the design must resolve these before implementation)

**C1. The adapter only detects divergence, so a refused edit leaves the buffer wrong.**
- Files: `src/ui/projected_action.rs:287-374`.
- Edits are recorded in `connect_insert_text` and `connect_delete_range`, which run before GTK's default handler, so the buffer is changed after the model has already refused.
- `ProjectedGroup::replace` invalidates the whole group on any `ProtectedContent`, `UnsupportedText` or `InvalidLocation` result. That includes a deletion that spans a virtual chapter separator (`projected_group.rs:51-65`).
- The result is `Err(...)` in `finish`, with the buffer already mutated. The module doc says "No buffer rollback is performed here", and no caller exists yet to do the rollback.
- Fix for the spec:
  - Veto before the default handler runs. In `connect_delete_range`, when `(start, end)` covers exactly one separator, call `buffer.stop_signal_emission_by_name("delete-range")` and route to `EditingSession::join_at_boundary(BoundaryKey)` (FR-12/14). Do the same for any range the model would refuse.
  - Where a veto is impossible (cut, drag, paste that spans chapters), have the owner restore the buffer from `session.manuscript().project().text`, then restore the saved `SelectionSnapshot`. `SelectionSnapshot::restore` already exists but nothing calls it.
  - Treat the group error as an explicit user-visible outcome, not only a smoke assertion.

**C2. Routing every action through `ProjectedGroup` defeats typing coalescing and exhausts the 50-entry history.**
- Files: `editing_session.rs:268-306`, `projected_action.rs`.
- `commit_projected_group` records "a group of its own" and ignores `_source`. It closes the open typing group first.
- If each GTK user action (one per keystroke) is committed this way, a typed word becomes N Undo steps. FR-05 and the 50-action cap are then useless.
- Use `replace_projected(expected, start, end, text, EditSource::Typing | Paste)` for single-replacement actions, so `grouping.rs` can merge them. Use `ProjectedGroup` only for multi-replacement actions: a selection replaced on IME commit, or cut-and-insert.
- The spec has to say where the line falls. Today's adapter makes no such distinction.

**C3. Per-keystroke cost is O(book), many times over, with no measurement gate on it.**
- Files: `projected_action.rs:368-374`, `editing_session.rs:215-264`.
- `reconcile` reads the full buffer text (`buffer.text(...)`) and compares it with `group.preview().text`. `preview()` runs `project()` again, which builds a full `String`.
- It runs at begin, at every `changed` signal and at end. `begin_projected_group` and `replace_projected` each also call `live.project()` for the equality check against `expected`. `ProjectedGroup::replace` calls `after.project()` for every replacement.
- That is roughly 6 to 8 full-book string builds and comparisons per keystroke. It is acceptable for the smoke books and not for a whole-book surface that MC-03 measures.
- Spec direction:
  - Debug builds keep the full `reconcile`.
  - Release builds use an incremental invariant: a view-side span map plus `char_count` compare, with a full compare only at structural events.
  - Alternatively, ask core for an incremental `Projection` update API driven by `ChangeReport`.
  - Make MC-03 measure this path explicitly.

**C4. Chapter spans and buffer offsets have no incremental sync model.**
- Files: `change_report.rs:19-30,71-85`, `manuscript.rs:38-66`.
- `ChapterChange.old` is in chapter-local scalar offsets, and entries are in the coordinates left by the previous entry. The buffer works in projected offsets. The view needs a retained `Projection.spans` map that it updates as it applies each change in order.
- The core offers no helper for that. `structure_changed == true` means "re-read the projection".
- Chapter sheets and titles are not in the projection, so they must be tags, anchors or sibling widgets. Their positions must follow the same map.
- Without a single owner of this map, tag ranges drift after Undo, Redo or a merge.

### Important

**I1. Programmatic buffer writes and re-entrancy.**
- Files: `window.rs:187-191`, `editor_view.rs:102-118`.
- `connect_changed -> schedule()` fires on every buffer mutation, including programmatic ones. It currently stays silent only because `enter_book` writes the text before `current` is set (`editor_view.rs:113`). This ordering is fragile.
- Applying a `HistoryStep` or reverting after a rejection will write to the buffer while the session is borrowed.
- Needed:
  - An `applying: Cell<bool>` guard that the adapter and any status handler honour.
  - No `RefCell<EditingSession>` borrow held while touching the buffer. A `BorrowMutError` can happen if a signal re-enters.
  - Remove the `connect_changed(schedule)` hook entirely. Dirtiness is the session's `FlushState`.

**I2. Native undo.**
- `manuscript_view()` enables undo (`editor_view.rs:71`), and `enter_book` toggles it.
- With the session as the only history, call `buffer.set_enable_undo(false)` once at construction and delete the toggling.
- Add `win.undo` and `win.redo` actions with `<Primary>z` and `<Primary><Shift>z`. Add `<Primary>y` only if the HIG and the reference wiki allow it.
- The text view binds those keys itself. Verify in a spike that the window-level accelerators win over `GtkTextView`'s own `text.undo` and `text.redo` shortcuts. I have not confirmed the dispatch order and am not asserting it.
- Undo and Redo return `Option<HistoryStep>`. `SessionError::Storage` is possible for structural entries because the barrier flush blocks. Use `can_undo` and `can_redo` to enable the actions.

**I3. Input paths other than typing.**
- Keys, cut, paste, drag-and-drop and Delete all arrive as insert-text and delete-range inside the view's `begin_user_action`.
- Cut and paste are one delete or insert, but paste over a selection is a two-replacement action. Paste must use `EditSource::Paste`, and a cut across chapters must be handled per C1.
- Drag inside the buffer produces insert plus delete in one user action. The order within the action matters for offsets, and the adapter takes offsets as given in signal order.
- GTK text with `\r`, NUL or U+FFFC is rejected by the model (`UnsupportedText`). Paste must be sanitised, or refused with a user message, not left to a silent group failure.
- IME preedit lives in the view, not the buffer. Only the commit reaches the buffer, so the model is unaffected until commit. That is the expected behaviour, but there is no test for it.
- The adapter takes an `Instant`-free path today. FR-05 time-based grouping needs the session clock, not any GTK timestamp.

**I4. The autosave replacement.**
- Files: `editor_view.rs:14-15,128-173`.
- `schedule` and `flush` become a pump driven by `poll()` and `next_flush_deadline()`.
- Pattern to follow:
  - After every edit, Undo, Redo, retry or reconcile, remove the previous `glib::SourceId` and call `timeout_add_local_once(deadline - clock.now())`.
  - On the timer, call `poll()`, map the returned `FlushState`, and re-arm if `next_flush_deadline()` is `Some`.
  - Hold `Weak<Self>`, as the current code already does.
- `next_flush_deadline` returns `now + REPLY_POLL_INTERVAL` while a job is in flight, so the re-arm loop is required, not optional. It returns `None` after an external change or an unrecoverable failure (M5D-08), so the UI must offer the explicit actions there: `retry_recovery`, `reconcile(KeepMine | ReloadAndReapply)` and reopen.
- `flush_and_wait` blocks the main thread. Use it only at window close, on return to the library, and as the barrier before structural commands. Document that in the spec and keep a bound in mind for MC-03.
- `flush()` returning `bool` is the current contract for `close_request` and `shelf()`. It maps to `Result<(), StorageFailure>`, and `Failed` has to keep the window open with focus on the banner action.

**I5. The status, banner and error text model is Error-only.**
- `error_text::message(&Error)` exists. Nothing renders `StorageFailure` or `FlushState`. Each of the five `StorageFailure` variants and the `recovered` flags need user text.
- The existing label plus Retry button must become a persistent banner (adw::Banner). Smoke golden lines and the Python keyboard smoke read `Line::Status`, so the report vocabulary will change.
- Every new string must be in `po/` (`tests/test_catalogs.py` fails on hardcoded user text). The existing `{count} · {state}` pattern is the model to follow.
- `Workspace.library_state_error` carries `#[allow(dead_code)]` with the comment "the error banner arrives with a later milestone". M6 is that milestone, so remove the allow.

**I6. `Workspace` is a god struct, and the editor logic is spread over three files by `impl Workspace`.**
- `editor_view.rs` (widgets and word count), `library_view.rs` (`open_book`, `create_book`) and `window.rs` all hold `impl Workspace` blocks.
- AGENTS.md 2.2 asks for a new module per new job. The session binding, the span map, the pump and the buffer sync form one job.
- Add one module, for example `src/ui/manuscript_buffer.rs`, that owns `Rc<RefCell<Option<EditingSession>>>`, the span map, the applying guard and the pump source. Keep `editor_view.rs` for widgets.
- Because `Workspace.current` is an `OpenedBook` that moves into the flush worker (M5D-01), replace it. `src/ui/smoke.rs:36` and `smoke/recovery.rs`, `smoke/failure.rs` read `state.current...manifest.book.id` and need a `book_id()` accessor.

**I7. Opening a book.**
- `enter_book` uses `OpenedBook::prose()`, which fails with `MultiChapterUnsupported`. Replace it with `EditingSession::open` plus `manuscript().project().text`.
- `EditingSession::open` reloads from the library, so `create_book` and `open_book` both hold an already-loaded `OpenedBook` that is then discarded. Take only the id.
- `open_book` has a pending-intent prompt, and `open` returns `RecoveryRequired` for the same case. Keep one path.
- `refuses_two_chapters` and its string "The current editor only supports one chapter…" become obsolete. Delete both, and remove the msgid from the catalogs.
- Books with protected content (non-plain-prose chapters) are rejected by `chapter_prose`. Decide in the spec whether M6 supports them. M4 round-trips them, so the view will otherwise refuse books the format holds.

### Suggestions

- `flush()` holds `self.current.borrow_mut()` across `library.save`, blocking I/O, and then `report(...)`. This is the pattern AGENTS 2.4 warns against. Do not carry it over. Take only what is needed, release it, then act.
- `update_status` counts words by splitting the whole prose on every save (`editor_view.rs:121`). That is O(book) per event. Maintain the count incrementally, or debounce it.
- `word_count_status` hides a `u32::try_from(...).unwrap_or(u32::MAX)` that is fine, but its comment and the `.replace("{count}")` templating should be shared with the new banner strings rather than copied.
- `ActionError` is documented as "Smoke-only, no translated message". Once it reaches the user (C1), add translated text, or map it to a model-level `Error` before display.
- `SelectionSnapshot` stores GTK char offsets as `i32`. Convert and validate once at the boundary, as `record` does with `usize::try_from`.
- `Clamp` at 720 px with a single `GtkTextView` is a placeholder. "Chapter sheets", "project window and panes" and "titles" need the canon at `docs/canon/ui-design-bible.md`. I did not check whether it exists, so apply the `ui-design-canon` canon-absent rule if it does not. Plan any pane as `AdwOverlaySplitView` or similar, with text-view focus, accessible labels and keyboard access written into the acceptance criteria.

### Tests and coverage baseline (read, not measured)

- `editor_view.rs`: one unit test, `status_shows_the_plural_word_count_and_the_save_state`. The rest is covered only through `--smoke`.
- `projected_action.rs`: no unit tests. Three smoke scenarios in `smoke/projected_group.rs` cover:
  - a single-chapter replace;
  - divergence rejected;
  - selection restore.
- Not covered anywhere in the UI path:
  - multi-chapter positive edits;
  - boundary keys;
  - paste, cut, drag and IME commit;
  - Undo and Redo through the UI;
  - pump timing;
  - failure classes in the UI;
  - rollback after a refusal.
- `smoke/failure.rs` exercises the old `flush()`, retry button and `MultiChapterUnsupported` paths. These will be rewritten, not extended.
- The golden `tests/golden/smoke-en.txt` and `tests/keyboard_smoke.py` pin the status vocabulary and the focus order.
- The Rust core is well covered (`editing_session/tests.rs` 1450 lines, plus per-module tests). A GTK-free test for the span map, the apply logic and the pump decisions is only possible if that logic is kept out of widget code.
- The injectable `Clock` makes the pump testable without GTK if the "what to do at this deadline" decision is a pure function.

### What was done well

- The M5 core is the right shape for this binding. Reports carry per-chapter ranges plus `structure_changed`, `HistoryStep` carries a place to reveal, and the pump never blocks.
- The adapter refuses to trust GTK offsets: it compares the buffer to the staged preview, rejects divergence, and keeps `SelectionSnapshot` separate. That is the right instinct, and the next step builds on it.
- The existing code already uses `Weak` in closures, does not allow a flush while the book is unreadable, and keeps `report(Line::...)` as a stable observable seam for the Python smoke.

### Spec Inputs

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