The report below was not written to `/home/stesura-dev/stesura/docs/specs/sp-20261223-m5-editing-session-m3-canon-decisions-assessment/editing-session-review.md`. This role is read-only, so the caller needs to save it. The review is static; I ran no tests. Paths are relative to `/home/stesura-dev/stesura-m5/crates/stesura-core/src`, at 54d21d3.

# Review: `editing_session.rs` and `editing_session/` (M5 pre-implementation)

## Summary

The module is a small, well-documented synchronous domain adapter. Roughly 290 of its 1690 lines are production code (lines 1-293). The other ~1400 lines are tests, in `mod tests` (294-1513) and `mod section_identity_tests` (1515+). `editing_session/projected_group.rs` is 76 lines.

The design is the exact opposite of what M5 needs on three points:
- History recording and persistence are one inseparable step.
- Any storage error sets `failed`, and the session is dead for good.
- Undo and Redo return only `bool`, with no caret, affected place or change report.

There is no grouping or coalescing beyond one `ProjectedGroup` per call. There is no threading anywhere in the module.

## Existing architecture (how it works today)

**History recording, coupled to persistence** (`editing_session.rs:191-210`)
- `persist_text(before, after)` calls `library.save_manuscript(...)` synchronously. That is a journaled, fsynced write that verifies the whole book. Only afterwards does it call `record(Action::Text{before, after: persisted})`.
- `execute` (212-227) does the same for structure: `command.apply`, then `record`.
- `undo` and `redo` (230-257) call `Action::revert` and `Action::apply`. These go through `restore_manuscript` or the `StructuralCommand` revert and apply, and each is again a synchronous durable write.
- This is risk R-02 exactly: every recorded edit costs a durable write whose cost grows with book size. The code comment at 18-20 says outright that it is "not an autosave policy".

**History data model** (15-47, 283-291)
- `actions: VecDeque<Action>` plus `cursor: usize`. `HISTORY_LIMIT = 50` counts raw actions, not user-level groups.
- `Action::Text` stores two whole `Manuscript` values (`before` and `after`). Chapters are `Arc<ChapterDocument>`, so unchanged chapters are shared.
- A worst-case history of 50 entries holds up to 100 manuscript snapshots. They are cheap only while edits touch few chapters, so memory needs measuring (MC-03).
- `record` truncates redo, pushes, and pops the front past the limit. There is no merging with the previous action.

**Grouping and coalescing**
- The only grouping is `ProjectedGroup` (`projected_group.rs`). It stages several replacements in memory and commits them as one action. It is spatial and explicit, not temporal.
- There is no word, pause, paragraph or paste coalescing, which is OQ-03 and risk R-03. Today one GTK user action yields one entry, so a typist gets about 50 keystrokes of Undo.
- The module has no clock and no time notion. OQ-03's "about 1 s" pause needs an injectable time source for GTK-free tests.

**Failure invalidation**
- The sticky `failed: bool` is set by `.inspect_err(|_| self.failed = true)` at lines 199, 203, 220, 239 and 254. From then on `require_active` returns `Error::ReopenRequired`.
- It is set indiscriminately for any error, including a recoverable pre-write `Error::ExternalChange`. The tests at 859-892, 1157 and 1437 pin this behaviour.
- The in-memory prose is not exposed after a failure. `book()` says "must not be used for new edits", and nothing hands the unsaved manuscript back. This is risk R-12 and what MC-02 asks to change.
- `src/ui/error_text.rs:17` tells the user "Copy your unsaved text and reopen the book". There is no reconcile path.

**Caret and affected place**
- `replace` and `replace_projected` return the caret `Position` (chapter UUID plus scalar offset) from `Manuscript::replace`. `commit_projected_group` returns `Option<Position>`, taken from the last staged edit.
- `undo` and `redo` return only `bool`. The `Action` holds no caret or selection. For text, the affected place would have to be derived by diffing `before` and `after`. For structure, `StructuralCommand` would have to expose the chapter it touched.
- `Manuscript::changed_chapters` (manuscript.rs:224) gives the changed chapters by `Arc::ptr_eq`. That is a ready primitive for a change report, but it is not exposed from the session.

**Change report**
- None exists. A view that wants to refresh after Undo must re-project the whole manuscript and compare.

**Threading**
- There is no `Send`, `Mutex`, `thread`, channel or timer in `editing_session` or in the storage write path. The only thread use is in storage tests (`library_state.rs`).
- `Library` is a plain `{root, books}` handle and `Clone`. `OpenedBook` is plain owned data (the `Manuscript` Arcs are not `Rc`). Nothing yet proves that `EditingSession` or `OpenedBook` is `Send`. Add a compile-time assertion.

## Findings by severity

### Critical for M5 (the design cannot meet FR-11, FR-13 or R-02 unchanged)

1. **`editing_session.rs:191-210` and `212-257`: history and persistence are one operation.**
   - Why it matters: the FR-11 off-thread debounced flush cannot be added without splitting them. The in-memory model must be mutated and recorded first. Persistence then becomes a separate step driven by a dirty-chapter set.
   - Fix: introduce a history type that owns `actions`, `cursor`, the grouping state and `HISTORY_LIMIT`, with no `Library` access. The session applies edits to an in-memory `Manuscript`. A separate flush unit takes a snapshot of the dirty chapters and calls `save_manuscript` on a worker.

2. **`editing_session.rs:199-203, 220, 239, 254` and `272-274`: `failed` poisons the session on any error.**
   - Why it matters: MC-02 requires that a storage failure keep the in-memory prose and provide reopen or reconcile. Today the session becomes unusable and the prose is stranded.
   - Fix: replace `failed: bool` with a state enum, for example `Clean`, `Dirty`, `FlushFailed(Error)` and `NeedsReconcile`. A flush failure keeps the manuscript and history readable, keeps accepting edits (the history stays in memory), and exposes `unsaved_manuscript()`.
   - Keep `requires_reopen` only for failures that really leave the disk ambiguous. Recovery after a journal failure should call `Library::recover_pending` (journal.rs:476).
   - Classify errors. A pre-write `ExternalChange` or `InvalidBook` is not the same as a post-publish failure.

3. **`editing_session.rs:230-257`: Undo and Redo have no caret or affected-place result.**
   - Why it matters: FR-13 requires "restores caret and affected place".
   - Fix: return a struct such as `HistoryStep { place: Position, changed: Vec<Uuid>, structural: bool }`, carried by `Action`. For a text action, store `caret_before` and `caret_after`. For a structural action, ask `StructuralCommand` for its chapter.

### Important

4. **No coalescing and no clock (OQ-03, R-03).**
   - Add an `EditKind` input (Typing, Delete, Paste, Structural) and an injected `Instant` or clock trait. Coalescing means merging `after` into the previous `Text` action, keeping the earliest `before`. Close the open group on any structural command, view change or close.
   - Do not pass `Instant::now()` internally, or the tests will be flaky.

5. **No change report.** Add a `ChangeReport` (changed chapter IDs, structure changed, caret hint) returned by every mutating call. Build it from `changed_chapters`, and let views subscribe or poll it.

6. **Chapter-boundary rules (OQ-01, OQ-02) are partly present.**
   - OQ-02 already holds: `Manuscript::replace` keeps boundaries, and the virtual newline cannot be removed (CLAUDE.md).
   - OQ-01 (Backspace at the start of an untitled chapter merges it into the previous one as one Undo step) is not in the session. It is a composite of a `StructuralCommand` merge plus text.
   - Composite text+structure actions are not representable: `Action` is `Text` or `Structure`, not a sequence. Make `Action::Composite(Vec<Action>)` revert in reverse order, and make it atomic for failures.

7. **`undo` and `redo` hit disk per step (`restore_manuscript`).** With a deferred flush they should only mutate memory, then mark dirty chapters. The existing check `out_of_band_structure_change_blocks_execute_and_undo` (1209) must be preserved at flush time. External-change detection moves from per edit to flush, so the policy for it is a spec decision.

8. **History is counted per raw action, not "at least 50 grouped actions".** Once coalescing exists, `HISTORY_LIMIT` counts groups, which satisfies FR-13 as written. Define this in the new history type. The test `mixed_history_retains_exactly_the_latest_fifty_actions` (418) will need to be reworked.

9. **File layout versus AGENTS.md section 2.6 / 2.2.**
   - 1690 lines is not a complexity breach by itself, since the production code is about 290 lines. But `mod tests` plus `section_identity_tests` are ~1400 lines.
   - Move the tests into `editing_session/tests/*.rs` (or `tests.rs`) before adding code. M5 adds history, grouping, flush, a change report and a failure state. Each is a distinct, nameable responsibility, so each gets its own module (AGENTS.md section 2.2, "A new job gets a new module").

### Suggestion

10. **`persist_text` has hidden control flow.** The `if before != after` wraps the whole body, and it sets `self.failed` in two `inspect_err` closures. Use an early return (`if before == after { return Ok(()) }`), and avoid mutating state inside the error closures once the state enum exists.
11. **`replace` and `replace_projected` and `begin_projected_group` all repeat `Manuscript::from_book` plus a projection compare.** That is the second-caller case. `from_book` per edit is O(chapters), and it becomes redundant when the session owns the live manuscript. Do not extract a forwarding helper (AGENTS.md section 2.3), but hold the manuscript in the session.
12. **`ProjectedGroup::caret` and `invalid`.** The `invalid` flag permanently invalidates the group (documented at 41-47). Keep this behaviour, but note it is the same "poison" pattern as finding 2, and arguably right here because a group is ephemeral.
13. The public `ProjectedEdit` has only pub fields and no builder. That is fine, and I would not change it.

## Tests: coverage baseline and gaps

- There are about 38 `#[test]` cases, all synchronous and all against real tempdir storage. Most are good: a chronological history of text and structure, noops preserve redo, an exact 50-action limit, an unsupported-block refusal, external change, a typed failed write via a `Write` fault enum (1429), Unicode, and section identity (MR-08, EC-29).
- The tests assert the contract that M5 must change. These need rewriting, not deleting: `storage_conflict_blocks_further_history_until_reopen` (859), `failed_inverse_changes_nothing_and_requires_reopen` (1157), `a_failed_write_is_typed_and_requires_reopen` (1437), and `history_availability_tracks_branching_and_storage_failure` (378).
- Gaps:
  - No coalescing or time tests.
  - No test that Undo or Redo returns a caret.
  - No off-thread flush test (debounce, flush on close, view change and focus loss, and a flush failure that keeps the prose).
  - No composite action test.
  - No test that a chapter-boundary edit (OQ-01, OQ-02) is one Undo step.
  - No `Send` assertion.
  - No latency or memory measurement on the NFR-01 and NFR-02 fixtures (MC-03).
  - No concurrent access test of the session handle held by two threads.
- The smoke in `src/ui/smoke/projected_group.rs` covers only `ProjectedGroup`. The live editor does not use `EditingSession` (CLAUDE.md).

## Spec Inputs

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