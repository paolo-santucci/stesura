# Consolidated assessment inputs: M5 editing session (+ M3 canon decisions)

Base: main 54d21d3, worktree ../stesura-m5. Per-module reports: editing-session-review.md, manuscript-document-review.md, storage-journal-review.md (same directory).

Cross-module concerns:
- History and persistence are one step today (EditingSession records and writes synchronously); sticky `failed` flag poisons the session on any error (MC-02 requires reversing it).
- Edit APIs return only a caret: no delta/change report, Undo/Redo return bool. Cross-chapter boundary Backspace/Delete is a silent no-op, OQ-01/OQ-02 undecided in code.
- Off-thread flush needs OpenedBook/Manuscript/Library to be Send (unverified), a flush barrier before structural commands, and fault seams are thread-local.
- editing_session.rs is 1690 lines (~1400 tests): split before adding code.
- M3 canon decisions part is docs-only (ui-design-bible.md, DEVELOPMENT.md); no assessment agent needed.

## editing-session

**Components and files affected**
- `editing_session.rs`: split off the tests first. Production code moves to `editing_session/{history,flush,state,change_report}.rs` (names are suggestions), with a thin `EditingSession` composing them.
- `editing_session/projected_group.rs`: reused. `into_candidate` needs the history type, not `Library`.
- `storage/journal/text_save.rs:74-98`: `save_manuscript` and `restore_manuscript` are the two write entry points. They must be callable from a worker thread with a snapshot of the dirty chapters. A `flush` will need to bypass the full-book verification unless that is cheap.
- `storage.rs`, `storage/structural_history.rs` (`StructuralCommand::apply` and `revert`: expose the touched chapter), `manuscript.rs` (`changed_chapters`, `Position`, `Projection`), `error.rs` (new variants for unsaved-prose or reconcile states), and `src/ui/error_text.rs` (user text for `ReopenRequired`). `src/ui/smoke/projected_group.rs` is the only current GUI consumer.

**Patterns to follow**
- Keep the GTK-free boundary (MC-01), the typed errors with `# Errors` Rustdoc, and the fault-injection test style (`Write` enum, tempdirs). Keep `Arc`-shared chapters and pointer-equality change detection.
- Keep an in-memory staged object (`ProjectedGroup`) that is never written on drop.
- Inject a clock for tests. Use explicit `drop(guard)` and visible lock scope (AGENTS.md section 2.4), and a bounded, documented worker. Do not add a dependency to parallelize.

**Anti-patterns to avoid propagating**
- A single sticky `failed: bool`, with state mutation inside `inspect_err` closures.
- Persisting inside the recording path. Rebuilding the whole `Manuscript` per edit (`from_book`).
- A `bool` return that discards what the view needs (caret, changed chapters).
- Growing the one 1690-line file instead of adding modules.

**Integration constraints**
- Offsets are Unicode scalars, and the virtual chapter newline cannot be removed. `Projection` and spans are the view contract, and a stale projection returns `Error::StaleProjection`.
- A pending journal blocks load and mutation until `recover_pending(id)`. Multi-file writes go through the journal under a per-book lock. Mutations re-verify `OpenedBook` against disk, and `ExternalChange` is the conflict signal.
- Section identity: `save_manuscript` assigns identifiers and `restore_manuscript` keeps them (MR-08). An Undo can leave an orphan section file (MR-12), which stays documented.
- `Library` is `Clone`, and another handle can change the book behind the session. Decide which of these flush must detect.
- The UI today does not call the session, so M5 has no live consumers. The contract is validated only by core tests and a smoke.

**Tech debt that blocks or complicates M5**
1. History and persistence are coupled (findings 1, 7).
2. The poisoned-session design (finding 2) must be changed together with its pinned tests.
3. The 1690-line file, with ~1400 lines of tests (finding 9). Split it first, to keep the diff reviewable and to stay under the 500 per-file complexity cap.
4. `Action` cannot express composites, and `Undo` and `Redo` carry no place information.
5. There is no clock abstraction.
6. Unknown `Send` status of `EditingSession` and `OpenedBook`. Check that early, because the off-thread flush depends on it.

**Test coverage baseline**
- About 38 passing-by-design tests exist, none for threading, grouping, time or caret on Undo. Several encode behaviour M5 will deliberately reverse. The core test floor is counted in CI (CLAUDE.md), so it must not drop when tests are rewritten. Any measurement for MC-03 must run on the NFR-01 and NFR-02 fixtures, which I did not locate or verify.

**Caveats:** I did not read the plan's milestone 5 text or `domain-core-assessment.md`. I read the spec's FR-11, FR-13, OQ-01..03 and R-02, R-03, R-12 only through grep excerpts (FR-13 and OQ-01..03 appear in full). The location of the NFR fixtures was not checked. I did not run tests, so the "38 tests" figure is a count of `#[test]` annotations and the `Send` question is unverified.

**Verdict:** this is an assessment, not a merge review, so there is no verdict. The M5 design must first restructure the module (findings 1-3, 9).

**Proposed lessons for the caller to persist (evolving-agent):**
- When assessing `EditingSession` for FR-11, FR-13 or MC-02 (M5), expect a sticky `failed` flag, synchronous persistence in the recording path, and a `bool` Undo result, and size the work around splitting history from flush. Also expect that ~1400 of the file's 1690 lines are tests, so splitting them is a prerequisite and not a refactor.
- When a workflow task asks code-reviewer to write a report file, return it inline and say it was not written. This role cannot write, and the caller persists it.

## manuscript-document

**Components and files affected**
- `manuscript.rs`: `Manuscript::replace`, `resolve`, `project`, `Projection`. It gains an edit-outcome and delta type and the boundary behaviour.
- `document/edit.rs`: `ChapterDocument::replace`, `split`, `Body::merged`. It gains a delta result, a non-panicking merge, and possibly an in-place single-block fast path.
- `document/offsets.rs`: add a cheap `visible_len`.
- `document.rs`: export surface.
- Callers to re-check: `storage/journal/text_save.rs` (`save_manuscript`, `manuscript_document`) and the journal tests that call `Manuscript::replace` (`switchover_tests.rs`, `fault_matrix.rs`, `tests.rs`).
- `editing_session.rs` (1690 lines) is the consumer and must be split into submodules before adding flush, history grouping, and the change report. That file is outside this review.

**Patterns to follow**
- Clone the handle list, mutate the copy with `Arc::make_mut`, and swap on success. This is atomic by construction.
- Typed errors and `# Errors` rustdoc.
- Offsets are scalar offsets within a chapter; cross-chapter positions are `(UUID, offset)`.
- Detect change by `Arc::ptr_eq`.

**Anti-patterns present to avoid propagating**
- An interim policy hidden in a function's doc-comment (OQ-02), and a silent no-op treated as success (item 1).
- Building a full index just to read a length (item 4).
- A `.expect` on a data-dependent invariant (`Body::merged`).
- An argument tuple used as a record, and a function that mixes planning with application.

**Integration constraints**
- `Position` and `Projection` are public and used by the storage tests, so changes to them need updated call sites.
- `Manuscript::replace` must stay all-or-nothing, and chapter IDs and order must not change inside it. `changed_chapters` returns `InvalidStructuralEdit` otherwise, so structural changes must go through `StructuralCommand`, not `replace`.
- Visible text may not contain `\r`, NUL or U+FFFC in a replacement.
- The virtual newline is never removable by `replace`.
- A selection reaching an unknown block or inline is refused as a whole.
- The change report must express edits as `(chapter UUID, old range, new length)` in scalar offsets, as the GTK buffer expects.

**Tech debt that blocks or complicates the feature**
- OQ-01 and OQ-02 are undecided in the code (items 1-2). The session cannot be specified until they are decided.
- No delta or outcome from edits (item 3).
- Cost per edit is O(chapter) to O(book) (item 4). Measure it before promising MC-03 numbers.
- `Body::merged` drops the right chapter's first-section marker and panics on shared identifiers (item 7).

**Test coverage baseline**
- Unit tests only. Counts: `manuscript.rs` 11, `edit.rs` 41, `offsets.rs` 15, `model.rs` 22, `book.rs` 21, `section_identity.rs` 12, `records.rs` 4.
- Well covered: scalar-versus-grapheme offsets, empty chapters, stanzas, unknown content protection, mark normalisation, sharing and `ptr_eq`.
- Not covered:
  - Backspace and Delete at a boundary as an editing outcome. The only boundary test asserts a no-op.
  - Selections ending at a chapter start or beginning at a chapter end across three or more chapters with section markers.
  - Emptying every chapter, and a manuscript left with only empty chapters.
  - Property or round-trip tests of `replace` followed by its inverse (no inverse or delta exists yet).
  - Latency and allocation measurements on large chapters (MC-03).
  - Merging bodies that carry section markers or share anchors.

**Verification:** no tests, clippy or fmt were run in this pass (read-only). I could not confirm that the author ran them.

**Verdict:** this is an assessment, not a merge review. The code is APPROVE-grade for what it does today. Items 1-3 must be settled in the M5 spec before implementation.

**Proposed lesson for persistence by the caller:** "When assessing Stesura manuscript or document code for the editing session, check first what the edit APIs return (caret only, no delta) and what a cross-chapter boundary edit does (silent no-op), because the change report and OQ-01/02 depend on both."

## storage-journal

**Components and files affected**
- `editing_session.rs` (1690 lines): split into `editing_session/{history,flush,report}.rs` plus `tests.rs`. Keep `projected_group.rs` as is.
- New module for the flush worker (name it by job, not "session helper"). It owns the thread, the channel and the debounce policy.
- `storage/journal/retained.rs` and `storage/journal.rs`: a "retain unsaved prose" entry point and a typed pre/post-publication error classification.
- `error.rs`: possibly a recoverable-flush variant distinct from `ReopenRequired`.
- `manuscript.rs`: expose the chapter diff to the change report (currently private).
- Possibly `document/edit.rs` if `Rc<SpanAttributes>` leaks into stored types.

**Flush design (constraints)**
- Hand the worker an owned `OpenedBook`, or hand snapshots to a worker that owns the book. Either way `OpenedBook`, `Manuscript` and `Library` must be `Send`.
  - Add the compile-time check from I2.
  - `Library` is `Clone`, so give the worker its own handle.
- The recording path must only mutate memory and send a snapshot (cheap: `Arc` chapters).
- Coalesce by flushing the latest manuscript only. `save_manuscript` diffs against the book, so skipped intermediate states cost nothing.
- Writes serialize through `lock_book`, which blocks without a timeout. Undo, Redo and structural commands must either go through the same worker or flush-and-wait first. Do not let two threads race on one `&mut OpenedBook`.
- A structural command needs a flush barrier (I4). OQ-03 also closes the undo group there.
- Section ids assigned during a save change the persisted bytes, so fold the result back into the recorded history entry (I5).

**Failure semantics (MC-02)**
- Keep the in-memory manuscript on every flush failure, and do not poison.
- Classify before and after publication.
  - `ExternalChange` before staging: nothing written. Offer reconcile (reload and reapply, or retain mine).
  - Failure after staging: run `recover_pending`, then reload.
  - `RecoveryRequired`: call `recover_pending` first.
- `ReopenRequired` should remain only for the unrecoverable case (for example an unreadable manifest).

**Patterns to follow**
- Mutate the caller's state only after the durable record is cleared.
- One typed error per outcome. Rustdoc `# Errors` sections as in `journal.rs`.
- A new job gets a new module (AGENTS.md section 2.2).
- Explicit control flow at call sites, with no helper that hides lock or error routing.

**Anti-patterns to avoid**
- Blanket `inspect_err(.. failed = true)`.
- Thread-local test seams in code that crosses threads.
- Adding more to `text_save.rs` or `journal.rs`.
- Silently re-baselining: never overwrite an observed external change.
- Weakening `baseline.verify` to meet latency without owner approval.

**Integration constraints**
- `OpenedBook` is `&mut`-only for persistence, and its baseline is the disk state.
- Text saves reject any change to chapter ids or order (`InvalidStructuralEdit`).
- A pending intent blocks `load` and every mutation until `recover_pending` runs.
- `recover_pending` does not update an open `OpenedBook`, so the caller must reload.
- The merge command refuses a titled second chapter. This matches OQ-01.
- Undo and Redo of text use `restore_manuscript` (no id assignment) and save uses `save_manuscript` (assigns).
- `HISTORY_LIMIT = 50` is a private const. FR-13 asks for at least 50 grouped actions, so decide whether the limit counts groups or edits.

**Tech debt that blocks or complicates**
- C1 (synchronous persistence), C2 (poison on any error), C3 (no reconcile API).
- I1 (full-book verify per flush), I3 (thread-local fault seam), I2 (`Send` unverified).

**Test coverage baseline**
- About 330 storage tests, with strong fault-injection and replay coverage.
- None for concurrent flush against Undo, failure-then-reconcile, `Send`, per-flush cost versus book size, or a composite action failing midway.
- The fault matrix runs on one thread only.

Relevant paths:
- `/home/stesura-dev/stesura-m5/crates/stesura-core/src/storage.rs`
- `/home/stesura-dev/stesura-m5/crates/stesura-core/src/storage/journal.rs`
- `/home/stesura-dev/stesura-m5/crates/stesura-core/src/storage/journal/text_save.rs`
- `/home/stesura-dev/stesura-m5/crates/stesura-core/src/storage/journal/lock.rs`
- `/home/stesura-dev/stesura-m5/crates/stesura-core/src/storage/baseline.rs`
- `/home/stesura-dev/stesura-m5/crates/stesura-core/src/editing_session.rs`

**Evolving-agent REFLECT (proposed lesson for the caller to persist):** When assessing storage for an editor-session feature, check three things before the rest of the design: whether persistence takes `&mut OpenedBook` (ownership for a worker), whether fault-injection seams are thread-local (they hide off-thread faults), and whether any error type separates "nothing written" from "partially published". These three decide the shape of the flush worker and of failure recovery.
