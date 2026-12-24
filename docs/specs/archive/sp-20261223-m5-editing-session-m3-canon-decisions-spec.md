> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] M5 editing session ready for views, with the M3 canon decisions

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 5
```

**Date**: 2026-12-23
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: <name, YYYY-MM-DD> · <name, YYYY-MM-DD>
**Status**: archived
**Archived-date**: 2026-12-23
**Plan ref**: `docs/plans/sp-20261223-m5-editing-session-m3-canon-decisions-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section.
     Why does this work exist? What user or system problem does it solve?
     Be specific: who is affected, how often, what breaks or is missing.
     If parent_spec is set, ground this section in the parent's §1 and the
     relevant milestone's FRs — do not reinvent context. -->

### 1.1 Parent and milestone

This spec decomposes Milestone 5 of the long-plan (parent `docs/specs/lp-20261217-stesura-1-0-spec.md`, plan `docs/plans/lp-20261217-stesura-1-0-plan.md`, "GTK-free editing session ready for views"). It covers parent FR-11 (debounced, off-thread, changed-files-only autosave) and parent FR-13 (one shared history of at least 50 grouped actions that restores caret and affected place), and it answers risks R-01 (chapter-boundary edits), R-02 (synchronous whole-book writes while typing), R-03 (one history entry per keystroke) and R-12 (a storage error poisons the session). Parent FR-12 (the failure banner) is Milestone 6. This spec also carries one small docs-only deliverable, the three Milestone 3 canon decisions of 2026-12-22 (section 1.4).

### 1.2 Current state (assessment at main 54d21d3)

- **History and persistence are one step.** `EditingSession` writes to disk inside the recording path, so every recorded edit is a synchronous, fsynced, whole-book-verified write and typing latency grows with the size of the book (R-02). Each GTK user action is one history entry, which gives about 50 keystrokes of Undo (R-03).
- **Any storage error poisons the session.** A sticky `failed` flag makes the session refuse work; Retry cannot succeed, and the unsaved prose is stranded (R-12). Tests pin this behaviour.
- **Views get too little back.** Edit APIs return only a caret; Undo and Redo return a bool. There is no change report, no place for Undo and no way to express a composite of text and structure.
- **Chapter boundaries are undecided in code.** A Backspace or Delete across a chapter boundary is a silent no-op that callers cannot tell from success; selections that span chapters follow an interim policy hidden in a doc comment (OQ-01, OQ-02). `Body::merged` can panic on shared identifiers and drops the right chapter's first section marker.
- **Threading is unproven.** Whether `OpenedBook`, `Manuscript` and `Library` are `Send` is unverified; the fault-injection seams are thread-local; `Library` is `Clone`, so another handle can change the book behind the session.
- **Structure.** `editing_session.rs` has 1,690 lines, about 1,400 of them tests, and must be split before new behaviour is added (500 complexity cap per file).
- **Consumers.** The GTK editor does not call the session yet; the only GUI consumer is the smoke in `ui/smoke/projected_group.rs`. The contract is validated by core tests only.

### 1.3 Problem and who is affected

Every author of a long book is affected on every keystroke. Until history is separated from persistence, the editor of Milestone 6 cannot meet parent NFR-01 (p95 input-to-render below 50 ms on a 150,000-word, 100-chapter book), cannot give a usable Undo, and can lose or strand typed text when a save fails or a file changes outside the app (vision promise P2). The core must give views a contract that is complete and tested without GTK (vision bet B1), so Milestone 6 only connects it.

### 1.4 Scope boundary

**In scope**
- History separated from persistence, with the grouping policy of OQ-03, at least 50 grouped actions, Undo and Redo returning caret and affected place, composite text and structure actions, and a change report for views (FR-13).
- The chapter-boundary rules of OQ-01 and OQ-02, adopted as written in the parent spec.
- A debounced, off-thread flush owned by the core, writing only changed chapters, with a flush-and-wait barrier, serialisation with Undo, Redo and structural commands, and flush state exposed to views (FR-11).
- Failure handling without poisoning: typed outcomes, retained in-memory prose, reconcile and reopen path (MC-02, R-12).
- Splitting `editing_session.rs`, `Send` checks and a measurement on the NFR-01 and NFR-02 fixtures (MC-03).
- Separate docs-only deliverable: the three M3 canon decisions in `docs/canon/ui-design-bible.md` and `DEVELOPMENT.md` (FR-31 to FR-36), in worktree `../stesura-m3docs`, branch `docs/m3-canon-decisions`, own draft PR. It contains no code.

**Out of scope**
- Any GTK change: connecting the editor to the session, disabling native `GtkTextView` undo, the failure banner, input-path smokes (Milestone 6, parent FR-12 and FR-14 onward).
- Changing the on-disk format or the journal protocol beyond a typed entry point to retain unsaved prose (Milestone 4 froze them).
- Notes, placeholders, Darlings and a title-preserving merge (Milestone 7; OQ-01 keeps titled chapters unmerged until Darlings can hold the title).
- Pagination, export, the paginated widget, and the drop cap itself (the docs task only records its deferral).
- Merging any branch, pushing to main, and dispatching `flatpak.yml` (not authorized; the owner authorized pushing both branches and opening draft PRs only).
- Whole-product acceptance: UAT gates stay at 0 of 6, and Orca, IME and Wayland behaviour are not claimed by this milestone.

Code branch: `feature/m5-editing-session` in worktree `/home/stesura-dev/stesura-m5`.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | Recording an edit mutates only in-memory state (manuscript, history, change report) and performs no disk I/O. | Must |
| FR-02 | One history holds at least 50 grouped actions, counting groups and not keystrokes, and evicts the oldest group when a 51st is closed. | Must |
| FR-03 | Consecutive typing is grouped into one history action until a word boundary, a paragraph break, a paste or a deletion closes the group (OQ-03). | Must |
| FR-04 | A pause of 1 s or more, measured on an injectable clock, closes the open typing group (OQ-03). | Must |
| FR-05 | The open group is closed before any structural command, view change and session close (OQ-03). | Must |
| FR-06 | Undo and Redo return the caret position and the affected place (chapter UUID and Unicode scalar range) of the action they reverse or replay. | Must |
| FR-07 | A composite action combining text edits and a structural command is one history entry and one Undo or Redo step. | Must |
| FR-08 | A composite action that fails midway leaves the manuscript, the history and the files on disk exactly as they were before it started. | Must |
| FR-09 | The editing session holds one history per open book, shared by every view that holds the session, and discards it on close. | Must |
| FR-10 | Every edit, Undo and Redo returns a change report listing each changed chapter as (chapter UUID, old scalar range, new scalar length) and whether chapter structure changed. | Must |
| FR-11 | Backspace at the start of an untitled chapter, or Delete at the end of the previous chapter, merges the two chapters as one Undo step (OQ-01). | Must |
| FR-12 | The same boundary key on a chapter with a title changes nothing and returns a typed refusal that views can distinguish from success (OQ-01). | Must |
| FR-13 | Deleting or typing over a selection that spans chapters removes the selected text, keeps every chapter boundary and title, and leaves emptied chapters in place (OQ-02). | Must |
| FR-14 | No edit removes the virtual newline between chapters. | Must |
| FR-15 | Merging two chapters whose bodies carry section markers or shared identifiers returns a typed error or a lossless result and never panics or drops a marker. | Must |
| FR-16 | The session schedules a flush after 800 ms without edits and at most 5 s after the first unflushed edit during continuous typing, on an injectable clock. | Must |
| FR-17 | Flush runs on a bounded worker thread owned by the core, and recording an edit never waits for a flush in progress. | Must |
| FR-18 | Flush writes only the latest snapshot, so edits made while a flush runs coalesce into at most one queued flush. | Should |
| FR-19 | A flush writes only the chapter files whose content changed since the last durable state. | Must |
| FR-20 | The session offers a flush-and-wait call that returns only when all earlier edits are durable, for view change, focus loss and close. | Must |
| FR-21 | Undo, Redo and structural commands are serialised with the flush worker, so no two threads mutate one open book at once. | Must |
| FR-22 | Section identifiers assigned during a flush are written back into the history entries, so Undo after a flush restores the persisted bytes. | Must |
| FR-23 | The types the worker needs (session state, open book, manuscript, library handle) are Send, enforced by a compile-time test. | Must |
| FR-24 | A storage failure keeps the in-memory prose and history intact and leaves the session accepting edits, Undo and Redo. | Must |
| FR-25 | A flush failure is reported as one typed outcome: nothing written (external change), partially published, recovery required, or unrecoverable. | Must |
| FR-26 | After an external change the session offers two explicit outcomes, keep my text (retain the unsaved prose without touching the changed files) and reload and reapply, and never re-baselines silently. | Must |
| FR-27 | After a failure past staging the session replays the pending intent, reloads the book and keeps the in-memory prose, and reports reopen-required only when the manifest or books cannot be read. | Must |
| FR-28 | A flush after a failure succeeds without reopening the session once the cause is cleared. | Must |
| FR-29 | The session exposes its flush state (clean, dirty, failed with outcome) so a view can show the banner of FR-12 of the parent spec. | Should |
| FR-30 | A reproducible measurement of recording latency, flush cost and memory including history is run on the NFR-01 and NFR-02 fixtures and recorded in DEVELOPMENT.md. | Must |
| FR-31 | The UI design bible records that an empty chapter shows the chapter head, page.pad-top, one empty line and page.pad-bottom (owner decision of 2026-12-22). | Must |
| FR-32 | The UI design bible records that top spacing is page.pad-top followed by the 4 em above the chapter head (owner decision of 2026-12-22). | Must |
| FR-33 | The UI design bible records that the drop cap is deferred to the paginated widget and is not drawn in the continuous editor (owner decision of 2026-12-22). | Must |
| FR-34 | DEVELOPMENT.md has a dated checkpoint naming the three decisions of 2026-12-22 and their source. | Must |
| FR-35 | DEVELOPMENT.md records that Orca was tested locally by the owner for the spikes and that IBus and AT-SPI readback were not performed. | Must |
| FR-36 | The M3 canon decisions ship as a docs-only draft pull request from branch docs/m3-canon-decisions that changes only the bible and DEVELOPMENT.md. | Must |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Performance | Recording an edit (apply, history, change report) is cheap on a long book. | p95 below 10 ms per edit on the 150,000-word, 100-chapter synthetic fixture, with zero file-system calls counted on the recording path; this is the core share of the 50 ms p95 of parent NFR-01. |
| NFR-02 | Performance | Recording is not blocked by a running flush. | p95 below 10 ms per edit while a flush with an injected 500 ms write is in progress (fixture of NFR-01). |
| NFR-03 | Scalability | History stays affordable on the large fixture. | Resident memory growth with 50 grouped actions on the 200,000-word, 100-chapter fixture is measured and recorded; [ASSUMED] provisional ceiling 64 MiB above the same session with an empty history. Budget fixed from the first measurement (parent NFR-02). |
| NFR-04 | Reliability | No word is lost across flush failures. | 100% of the fault matrix (each failure kind of FR-25 at each stage, repeated with an edit during the flush) ends with all typed text present in memory or on disk; zero losses (parent NFR-03). |
| NFR-05 | Reliability | The unflushed window is bounded. | At most 5 s of typing is unflushed at any time, asserted on an injected clock. |
| NFR-06 | Efficiency | A flush writes only what changed. | One edit in one chapter of the 100-chapter fixture writes exactly 1 chapter file; unchanged chapter files are not rewritten. |
| NFR-07 | Portability | The session stays GTK-free and dependency-free. | cargo test --locked -p stesura-core passes with no GTK, GIO or GLib in its dependency tree; Cargo.lock gains 0 new packages. |
| NFR-08 | Maintainability | The session is split into cohesive modules. | editing_session tests live in their own file; no source file exceeds aggregate cyclomatic complexity 500; the counted core test floor in CI does not decrease. |
| NFR-09 | Testability | Timing behaviour is deterministic. | 0 grouping or debounce tests depend on wall-clock sleeps; all use the injected clock. |
| NFR-10 | Data safety | Verification against disk is not weakened for speed. | Baseline verification still runs on every write path; the diff of the change removes 0 verification calls. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

This spec has two independent deliverables. The **code deliverable** (FR-01 to FR-30) lives entirely in `crates/stesura-core` plus one mechanical call-site update in the smoke; it touches no file that the `ui-design-canon` UI-touch predicate matches, so no canon component or state applies to it. The **docs deliverable** (FR-31 to FR-36) edits the canon itself and uses only canon token IDs (`page.pad-top`, `page.pad-bottom`, `type.chapter-head`) and the canon's own §6.4 vocabulary; it invents no token.

Architecture decisions of this spec are numbered **M5D-NN** (the parent uses D-NN, Milestone 4 used MR-NN; both are cited unchanged).

| ID | Decision | Reason |
|----|----------|--------|
| M5D-01 | **Ownership transfer, not shared state.** The session owns the `OpenedBook`. For a flush it *moves* the book, a cloned `Library` handle and a `Manuscript` snapshot into a job for the worker; the reply moves the book back. While the book is away the session records edits in memory only. There is no `Mutex` or `RwLock` around the book. | FR-21 holds by construction: exactly one thread holds `&mut OpenedBook` at any time, and the compiler enforces it. AGENTS.md 2.4 (no hidden guards, no lock held across I/O) is satisfied without a lock. |
| M5D-02 | **Pump model for time.** The core owns the policy (800 ms, 5 s, retry interval) and the worker thread; the host loop wakes the session at `next_flush_deadline()` and calls `poll()`. Every session call also pumps (drains replies, starts a due flush). No timer thread exists in the core. | Folding a flush result back into history (FR-22) must happen on the session's own thread. A pumped deadline is deterministic under an injected clock (NFR-09) and maps to one GLib timeout in Milestone 6 without the core depending on GLib. |
| M5D-03 | **Injected clock.** `Clock: Send + Sync` with `SystemClock` for production and a test-only manual clock; the session reads time only through it. | FR-04, FR-16, NFR-05 and NFR-09: grouping and debounce tests advance time explicitly, no sleeps. |
| M5D-04 | **History counts closed groups.** At most 50 closed groups plus one open group; the open group counts once it closes, and closing the 51st evicts the oldest closed group (OQ-M5-02). | FR-02. |
| M5D-05 | **Grouping rule** (OQ-03, OQ-M5-04, OQ-M5-06): an edit extends the open group only when it has the same kind (typing or deletion), is contiguous with the group's caret, follows the previous edit by less than 1000 ms, and the group has not just ended a word. Typing a whitespace scalar ends the word: it joins the current group and the next scalar opens a new one. A paragraph break (replacement holding a line feed), a paste, and typing over a non-empty selection are each a group of their own. Consecutive single deletions (a Backspace or Delete run) coalesce into one deletion group under the same pause and contiguity rules. A structural command, `close_group()`, Undo, Redo and `close()` close the open group. | FR-03 to FR-05. The deletion-run coalescing is a refinement OQ-03 does not spell out; without it a run of 50 Backspaces would use the whole history (R-03). It is surfaced for §8 in the architect's report. |
| M5D-06 | **Section identity per chapter, then fold-back.** A flush asks storage to give section identity (MR-08) only to the chapters whose current content came from a recorded edit; chapters whose content came from Undo or Redo are written as they are. After a successful flush, every chapter of the live manuscript and of every history state that is the same allocation as a chapter of the saved snapshot is replaced by the chapter the save left in the book. | FR-22 and the M4 lesson that Redo must write the identifiers the edit persisted. Pointer identity (`Arc::ptr_eq`) is the existing change-detection idiom, so the fold-back costs at most 100 chapters times 100 states of pointer comparisons. |
| M5D-07 | **Failures are classified by the state of the disk after them** (FR-25), on the worker: no intent pending and nothing published is *nothing written* (or *external change* when the cause is `ExternalChange` or replay kept both versions); an intent pending with at least one destination already holding its after text is *partially published*; an intent pending with nothing published is *recovery required*; an unreadable manifest or a failed recovery is *unrecoverable*. For the two pending kinds the worker runs `recover_pending` and reloads the book at once (FR-27). | MC-02 and R-12: the session never poisons itself. Classification needs a read-only look at the pending intent, added as its own module (a new job gets a new module). |
| M5D-08 | **Retry policy.** After *nothing written*, *partially published* or *recovery required* the session retries once per debounce interval (800 ms after the failure, then every 800 ms) while dirty. After *external change* automatic retries stop; an explicit `flush_and_wait()` retries and fails again with the same outcome until the author picks a reconcile choice (FR-26). After *unrecoverable* only `retry_recovery()` touches the disk. | FR-28 (at most one attempt per interval) and FR-26 (never re-baseline silently, never overwrite). Retrying an external change every 800 ms would only repeat the same verification. |
| M5D-09 | **Reconcile at chapter granularity** (OQ-M5-08, OQ-M5-09). *Keep my text* writes every chapter the session changed since the last durable state into the existing conflicts area (`conflicts/<id>/manuscript/<chapter>.md` plus `record.toml`), with the existing retention reasons (`Diverged` when the disk holds a third text, `NotApplied` when it still holds the session's baseline), then reloads the book. *Reload and reapply* reloads the book and, per chapter UUID, takes the session's text where only the session changed it, the disk's text where only the disk changed it, and for a chapter both changed keeps the disk's text in the book and the session's text in the conflicts area, reported as a typed conflict. Either choice clears the history. | No new file format: the retained-copy record of Milestone 4 already carries both reasons. Overlap detection inside a chapter would need a three-way text merge the core does not have; per-chapter keeps both texts whole (STO-04, STO-05). History states from before a reload can name chapters the disk no longer has, so they cannot be undone safely. |
| M5D-10 | **Chapter boundary as an explicit outcome** (OQ-01, OQ-02, OQ-M5-07). A deletion whose range is exactly one virtual separator returns `EditOutcome::BoundaryKey` and changes nothing; the view then calls `join_at_boundary`, which merges an untitled following chapter as one history entry or returns a typed refusal (titled chapter, or a following chapter that opens with a marked section that `Body::merged` cannot yet carry, MR-20). Any other cross-chapter selection follows OQ-02 through `Manuscript::replace`. | Recording a text edit stays I/O-free (FR-01); a merge is a journaled structural command and must not hide inside `replace`. The refusal is a domain outcome, so it is an enum, not an `Error` (AGENTS.md 2.5). |
| M5D-11 | **Structural work runs on the session thread after a barrier.** A structural command, a composite with a structural step, and the Undo or Redo of either first flush and wait, then prepare the command against the now-durable book and apply it synchronously. Structural requests are therefore passed unprepared (`StructuralRequest`). | Preparing a merge or split captures the chapter texts from the baseline; they are only correct once every earlier edit is durable. The existing structural fault tests keep running on the test thread unchanged. Parent NFR-01 forbids main-thread I/O *while typing*; a structural command is a discrete action. |
| M5D-12 | **Three error channels.** Text edits return the crate `Error` (validation only, never storage). Flush outcomes are `StorageFailure` (`Clone`, cause kept as `Arc<Error>`). Structural commands, composites, Undo and Redo return `SessionError` (rejected request, or a storage failure). No `Error` variant is added or removed. | `Error` is not `Clone` (it holds `io::Error`), and `FlushState` must be readable many times (FR-29). Leaving `Error` unchanged keeps `src/ui/error_text.rs` untouched (out of scope). |
| M5D-13 | **Composite atomicity by compensation** (FR-07, FR-08). Steps run in order; each structural step is preceded by a flush of the text steps before it. If a step fails, the steps already applied are reverted in reverse order (text in memory, structure with its own `revert`), the reverted text is written back, and history is not touched. | Storage has no multi-command transaction, and adding one would change the frozen journal (out of scope). |
| M5D-14 | **Send is enforced in the production build.** A `const` assertion in `flush_worker.rs` requires `Send` for the job, the reply, `OpenedBook`, `Manuscript`, `Library` and `StorageFailure`; a `compile_fail` doctest proves the assertion rejects an `Rc`. | FR-23 without a new crate (NFR-07 forbids trybuild). The only `Rc` in the core is inside the transient flattening of `document/edit.rs`; if the assertion fails, that `Rc` becomes an `Arc` in the same task. |
| M5D-15 | **Worker test hooks instead of global seams.** In test builds a job carries hooks: a fault plan the worker arms on its own thread with the existing `fault::fail_at`, and a gate channel that holds the job before the write. | The fault plan is thread-local by design (parallel tests); arming it on the worker keeps that, and the gate makes "edit while a flush is running" deterministic without sleeps (NFR-02, NFR-09). |
| M5D-16 | **Measurement as ignored release tests.** Latency, flush cost and memory run as `#[ignore]` tests in `editing_session/tests/measure.rs` on fixtures from one shared, seeded generator (moved from `markdown/performance.rs` into `testing/book_fixture.rs`); memory is the resident-set delta read from `/proc/self/statm` with one test thread, plus the count of chapter allocations held only by history. | FR-30, MC-03. No benchmark crate (NFR-07). The generator already exists for 150,000 words; the second caller (the session) asks it instead of copying it (AGENTS.md 2.2). |
| M5D-17 | **The hot path is the position API.** `replace(TextEdit)` costs O(touched chapters). `replace_projected` keeps its full projection comparison (O(book)) as a data-safety check, is measured beside it, and is not optimised in this milestone. | NFR-01 is measured on what Milestone 6 is expected to call; weakening the stale-projection check would trade safety for speed without approval. |
| M5D-18 | **Close is explicit.** `close(self)` closes the group, flushes and waits, stops the worker and drops the history; on failure it hands the session back with the failure. `Drop` waits for an in-flight job, never starts a write and never panics. | FR-09, FR-20. A destructor cannot report a failure, so it must not be the path that writes the last edits. Milestone 6 calls `close` on window close. |

**Parallel branches.** The code branch `feature/m5-editing-session` and the docs branch `docs/m3-canon-decisions` both append a checkpoint at the end of `DEVELOPMENT.md` and share no other file. Whichever merges second rebases on main and keeps both checkpoints in date order; neither edits an earlier checkpoint. No other SP plan is in flight (`docs/plans/` holds only the LP plan and the archive at main 54d21d3).

### 4.1 Components involved

**Code deliverable** (paths below `crates/stesura-core/src/` unless stated)

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `editing_session.rs` | Existing, rewritten | Facade only: module docs, the public `EditingSession` API of §5.1, composition of the submodules below, re-exports. Its tests move out first, as a pure-move commit (NFR-08). |
| `editing_session/history.rs` | New | `History`: closed groups, the open group, cursor, 50-group eviction (M5D-04), the entry shape (text steps, structural steps, carets, forward change list) and the identity fold-back (M5D-06). No storage access. |
| `editing_session/grouping.rs` | New | Pure rule of M5D-05: given the open group's shape, the new edit's shape and the time, answer *extend* or *close*. |
| `editing_session/clock.rs` | New | `Clock` trait and `SystemClock` (M5D-03). |
| `editing_session/change_report.rs` | New | `ChangeReport`, `Place`, `HistoryStep`; builds the report of an edit from the manuscript's per-chapter changes and inverts a forward change list for Undo (FR-06, FR-10). |
| `editing_session/boundary.rs` | New | OQ-01/OQ-02 decisions: whether a separator-only deletion may join, and which refusal applies (M5D-10). |
| `editing_session/structure.rs` | New | `StructuralRequest` to prepared `StructuralCommand` against the current book; composite execution with compensation (M5D-11, M5D-13). |
| `editing_session/flush_schedule.rs` | New | Pure debounce policy: 800 ms after the last edit, at most 5 s after the first unflushed edit, retry interval and suspension (FR-16, M5D-08, NFR-05). |
| `editing_session/flush_worker.rs` | New | The only `std::thread` of the core: one worker per session, a bounded channel of capacity 1, job and reply types, on-worker classification and recovery, `Send` assertions (FR-17, M5D-01, M5D-07, M5D-14, M5D-15). |
| `editing_session/failure.rs` | New | `StorageFailure` and its classification from an `Error` plus the pending-intent probe (FR-25, M5D-07). |
| `editing_session/reconcile.rs` | New | The per-chapter three-way plan of *reload and reapply*, and the sequencing of *keep my text* (FR-26, M5D-09). |
| `editing_session/projected_group.rs` | Existing | Unchanged behaviour; `into_candidate` compares against the session's live manuscript instead of a fresh `Manuscript::from_book`. |
| `editing_session/tests.rs` and `editing_session/tests/*.rs` | New (moved, then extended) | The 38 existing tests, split by concern (history, projected, section identity, structure), then the new grouping, boundary, flush, failure, reconcile, send and measure tests. Tests that pin synchronous persistence, the sticky flag and the silent boundary no-op are rewritten, not deleted (OQ-M5-12). |
| `manuscript.rs` | Existing, modified | `replace` returns `ReplaceOutcome` with per-chapter changes; new crate-internal `separator_only` (boundary detection) and `replace_shared` (fold-back). |
| `document/edit.rs` | Existing, modified | `Body::merged` returns a `Result`: no panic on shared identifiers, typed refusal for a marked first section of the right body (FR-15). |
| `storage/journal/merge_change.rs` | Existing, modified | Propagates the `Result` of `Body::merged`; `ChapterMerge::prepare` then refuses instead of losing a mark. |
| `storage/journal/text_save.rs` | Existing, modified (decision site only) | `SectionIdentity` gains a per-chapter variant; the decision in `build_document_intent` becomes a per-chapter lookup. No new function is added to this file. |
| `storage/journal/text_flush.rs` | New | `Library::flush_manuscript`: the text save the worker calls, with per-chapter identity (M5D-06). Verification unchanged (NFR-10). |
| `storage/journal/progress.rs` | New | `Library::pending_progress`: read-only classification of a pending intent's destinations, under the book lock (M5D-07). |
| `storage/journal/unsaved.rs` | New | `Library::retain_unsaved`: writes unsaved chapters into the conflicts area through the existing `retained::retain` (M5D-09). |
| `storage/journal/lock.rs`, `storage.rs` | Existing, test-only addition | A test-only, per-thread counter of storage entry points (`lock_book`, `load`) so tests can assert zero storage calls on the recording thread (NFR-01). |
| `storage/journal/fault.rs` | Existing, unchanged | Still thread-local; the worker arms it on its own thread (M5D-15). |
| `testing.rs` to `testing/book_fixture.rs` | New (moved generator) | Seeded book fixtures of the NFR-01 (100 chapters, 150,000 words) and NFR-02 (100 chapters, 200,000 words) sizes, with a count check that refuses a mismatch (FR-30). |
| `markdown/performance.rs` | Existing, modified | Uses the shared generator; its assertions and numbers are unchanged. |
| `error.rs` | Existing, doc only | No variant change. The Rustdoc of `ReopenRequired` states that the session no longer produces it (M5D-12); removing it needs a GTK change and is left to Milestone 6. |
| `src/ui/smoke/projected_group.rs` (application crate) | Existing, mechanical | `Manuscript::from_book(session.book())` becomes `session.manuscript()` (3 call sites). Its stdout, diffed against `tests/golden/smoke-en.txt`, must not change. This is the only file outside the core that the code branch touches. |
| `DEVELOPMENT.md` | Existing, appended | M5 checkpoint with the MC-03 numbers, hardware, commit and CI evidence (FR-30). |

**Docs deliverable** (worktree `../stesura-m3docs`, branch `docs/m3-canon-decisions` from main)

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `docs/canon/ui-design-bible.md` §6.4 Manuscript page | Existing, modified | New state row *Empty chapter*: chapter head (`type.chapter-head`), `page.pad-top`, one empty line, `page.pad-bottom` (FR-31). Top-spacing rule: `page.pad-top`, then the 4 em above of `type.chapter-head` (FR-32). The anatomy keeps "with drop cap on the first" for the paginated page and adds that the continuous editor does not draw it, marked as a deferred canon gap with the canon's own gap vocabulary (FR-33). |
| `docs/canon/ui-design-bible.md` §4.4 Page geometry | Existing, modified only if needed | One sentence that the `page.pad-top` row is also the top of an empty chapter, if §6.4 alone does not make it unambiguous; token values (70 px, 90 px) unchanged (FR-32 negative). |
| `docs/canon/ui-design-bible.md` §10 Open points | Existing, modified | The drop-cap deferral listed as an open point owned by the paginated widget (FR-33). |
| `DEVELOPMENT.md` | Existing, appended | Checkpoint dated 2026-12-22 with the three owner decisions, the Orca statement and the unperformed IBus and AT-SPI readback, UAT 0 of 6 (FR-34, FR-35). |

### 4.2 Component interactions

Typing, a debounced flush with an edit during it, and the section-identity fold-back:

```mermaid
sequenceDiagram
    autonumber
    participant V as View (M6, or a test)
    participant S as EditingSession
    participant H as History
    participant F as FlushSchedule
    participant W as Flush worker thread
    participant L as Library and journal
    V->>S: replace(TextEdit typing)
    S->>H: grouping rule, extend or close, then record
    S->>F: note edit at clock.now()
    S-->>V: EditOutcome Applied with caret and ChangeReport
    V->>S: poll() at next_flush_deadline()
    S->>F: due?
    F-->>S: yes, 800 ms since last edit
    S->>W: FlushJob moves book, library clone, snapshot, chapters to identify
    V->>S: replace(TextEdit typing) while the job runs
    S->>H: record in memory only, book is away
    S-->>V: EditOutcome Applied
    W->>L: flush_manuscript, verify baseline, journal, publish changed chapters
    L-->>W: Ok, book holds identified chapters
    W-->>S: FlushReply moves book back with Ok
    V->>S: poll()
    S->>H: fold back identified chapters by pointer
    S->>F: still dirty, schedule next flush
    S-->>V: FlushState Dirty
```

A flush that meets an external change, and the author's reconcile choice:

```mermaid
sequenceDiagram
    autonumber
    participant V as View
    participant S as EditingSession
    participant W as Flush worker thread
    participant L as Library and journal
    S->>W: FlushJob
    W->>L: flush_manuscript
    L-->>W: Err ExternalChange before staging
    W->>L: pending_progress
    L-->>W: nothing pending
    W-->>S: FlushReply book unchanged, StorageFailure ExternalChange
    S-->>V: FlushState Failed ExternalChange, prose and history kept
    Note over S: automatic retries suspended, edits still accepted
    V->>S: reconcile(ReloadAndReapply)
    S->>L: load the book again
    L-->>S: fresh OpenedBook
    S->>S: per chapter take mine, take theirs, or conflict
    S->>L: retain_unsaved for conflicting chapters
    L-->>S: RetainedCopy list
    S-->>V: Reconciled Reapplied with conflicts, history cleared, state Dirty
```

A Backspace at the start of an untitled chapter (OQ-01):

```mermaid
sequenceDiagram
    autonumber
    participant V as View
    participant S as EditingSession
    participant W as Flush worker thread
    participant L as Library and journal
    V->>S: replace deleting exactly the separator
    S-->>V: EditOutcome BoundaryKey retained and removed
    V->>S: join_at_boundary(key)
    S->>S: close open group, title and mark checks
    S->>W: barrier flush of earlier edits
    W-->>S: Ok, book home and durable
    S->>L: ChapterMerge prepare and apply
    L-->>S: Ok
    S->>S: rebuild live manuscript from book, record one entry
    S-->>V: BoundaryOutcome Joined with caret at the join
```

### 4.3 Data flow

1. **Recording (session thread, no I/O).** A view sends a `TextEdit` (positions in Unicode scalars, the replacement, and whether it is typing or a paste). The session refuses it with a validation `Error`, or applies it to its live `Manuscript` with the existing all-or-nothing `Manuscript::replace`, which now also returns the per-chapter changes. The grouping rule extends the open group or closes it and opens a new one; the entry stores the manuscript before the group, the manuscript after it (both share untouched chapters by `Arc`), the caret before and after, and the forward change list. The chapters the edit touched are marked "identify on flush". The session notes the edit time on the schedule and returns `EditOutcome::Applied` with the caret and a `ChangeReport`. No `Library` method is called (NFR-01).
2. **Flush (worker thread).** When the schedule is due and the book is home, the session moves the book, a `Library` clone, the live manuscript (a vector of `Arc` clones) and the set of chapters to identify into a job. The worker calls `flush_manuscript`, which reuses the Milestone 4 text save: chapters that are not the baseline's allocation are serialised, only files whose bytes differ are written, through one journal intent, with full baseline verification. The worker replies with the book. Edits made meanwhile only mark the session dirty, so at most one further flush follows, with the latest snapshot (FR-18).
3. **Fold-back (session thread).** On success the session rebuilds the persisted manuscript from the returned book, replaces every chapter allocation of the snapshot that the save changed (identity assigned) in the live manuscript and in every history state, clears "identify on flush" for the written chapters, and sets the state to clean, or dirty if edits arrived meanwhile.
4. **Undo and Redo.** A text entry is undone or redone in memory: the live manuscript becomes the entry's before or after state, the chapters it sets are marked "write as is", the result carries the caret and affected place, and the change report is the inverse (Undo) or the forward list (Redo). An entry with a structural step first flushes and waits, then runs the step's `revert` or `apply` against the durable book and rebuilds the live manuscript from it.
5. **Failure.** A failed flush returns the book unchanged (Milestone 4 refreshes `OpenedBook` only after the intent is cleared) together with a classified `StorageFailure`. The live manuscript and history are never touched by a failure. For pending intents the worker has already run `recover_pending` and returns a freshly loaded book instead; the live manuscript then differs from it by bytes and the next flush writes exactly the remaining difference.
6. **Reconcile.** Only after an external change: the session reads the book again and applies M5D-09; conflicting or kept chapters go to the conflicts area through `retain_unsaved`, which writes nothing else.
7. **Close.** `close` closes the group, flushes and waits, ends the worker (dropping its channel and joining it) and drops the history (FR-09).

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

The contract is a Rust library API; there are no HTTP endpoints. Marks: `+` added, `~` modified (breaking for existing callers), `-` removed (breaking). The only callers outside the core are the three call sites of the smoke (§4.1). Every public item gets Rustdoc with `# Errors` (and `# Panics` where one exists) as AGENTS.md 2.1 requires.

### 5.1 New or changed API endpoints

**Clock** (`editing_session/clock.rs`, re-exported from `editing_session`)

```rust
+ pub trait Clock: Send + Sync {
      /// Monotonic now. Production reads Instant::now(); tests advance a manual clock.
      fn now(&self) -> Instant;
  }
+ pub struct SystemClock;            // impl Clock
```

**Edit input and outcome** (`editing_session.rs` and `change_report.rs`)

```rust
+ #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum EditSource { Typing, Paste }      // deletion and paragraph break are derived from the edit

+ #[derive(Clone, Copy, Debug)]
  pub struct TextEdit<'a> {
      pub start: Position,                   // Unicode scalar positions (chapter UUID, offset)
      pub end: Position,
      pub text: &'a str,
      pub source: EditSource,
  }

+ #[must_use]
  #[derive(Debug, PartialEq, Eq)]
  pub enum EditOutcome {
      /// Recorded in memory; caret after the edit and what views must redraw.
      Applied { caret: Position, report: ChangeReport },
      /// Nothing changed and no history entry was made (OQ-M5-06).
      Unchanged,
      /// The deletion covers exactly the virtual separator between two chapters.
      /// Nothing changed; call join_at_boundary (OQ-01, FR-11, FR-12).
      BoundaryKey(BoundaryKey),
  }

+ #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub struct BoundaryKey { pub retained: Uuid, pub removed: Uuid }   // previous chapter, next chapter

+ #[must_use]
  #[derive(Debug, PartialEq, Eq)]
  pub enum BoundaryOutcome { Joined(HistoryStep), Refused(BoundaryRefusal) }

+ #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum BoundaryRefusal {
      TitledChapter,     // the chapter that would be absorbed has a title (OQ-01, until Darlings)
      MarkedSection,     // it opens with a marked section that a merge cannot yet carry (MR-20)
  }

+ #[derive(Clone, Debug, Default, PartialEq, Eq)]
  pub struct ChangeReport {
      /// In application order; each range is in the coordinates left by the previous entry.
      pub chapters: Vec<ChapterChange>,
      /// True when chapters were added, removed, reordered or retitled: re-read the projection.
      pub structure_changed: bool,
  }

+ #[derive(Clone, Debug, PartialEq, Eq)]
  pub struct Place { pub chapter: Uuid, pub range: Range<usize> }   // OQ-M5-05

+ #[derive(Clone, Debug, PartialEq, Eq)]
  pub struct HistoryStep { pub caret: Position, pub place: Place, pub report: ChangeReport }
```

`ChapterChange` is defined in `manuscript.rs` (it is a manuscript fact) and re-exported:

```rust
+ #[derive(Clone, Debug, PartialEq, Eq)]
  pub struct ChapterChange { pub chapter: Uuid, pub old: Range<usize>, pub new_len: usize }

+ #[derive(Clone, Debug, PartialEq, Eq)]
  pub struct ReplaceOutcome { pub caret: Position, pub changes: Vec<ChapterChange> }

~ pub fn Manuscript::replace(&mut self, start: Position, end: Position, replacement: &str)
      -> Result<ReplaceOutcome>                           // was Result<Position>
  // Errors unchanged: InvalidLocation, UnsupportedText, ProtectedContent; nothing changes on error.
  // A selection across chapters still keeps every chapter and its title (OQ-02, FR-13);
  // an empty change list means nothing changed.

+ pub(crate) fn Manuscript::separator_only(&self, start: Position, end: Position) -> Option<(Uuid, Uuid)>
      // Some((previous, next)) when start is the end of a chapter and end the start of the next.
+ pub(crate) fn Manuscript::replace_shared(&mut self, from: &Arc<ChapterDocument>, to: &Arc<ChapterDocument>)
      // Replaces the chapter that is the same allocation as from; for the fold-back (M5D-06).
```

**Structural input**

```rust
+ #[derive(Clone, Debug, PartialEq, Eq)]
  pub enum StructuralRequest {
      Rename { chapter: Uuid, title: Option<String> },
      Reorder { chapter: Uuid, destination: usize },
      Delete { chapter: Uuid },
      Split { chapter: Uuid, offset: usize },
      Merge { retained: Uuid, removed: Uuid },
  }

+ #[derive(Clone, Debug, PartialEq, Eq)]
  pub enum CompositeStep {
      Text { start: Position, end: Position, text: String },
      Structure(StructuralRequest),
  }
```

**Flush state and failures** (`failure.rs`)

```rust
+ #[derive(Clone, Debug)]
  pub enum FlushState { Clean, Dirty, Failed(StorageFailure) }       // FR-29

+ #[derive(Clone, Debug)]
  pub enum StorageFailure {                                          // FR-25
      /// A file changed outside Stesura; nothing of this session was written to it.
      ExternalChange,
      /// No intent is pending and no destination changed (I/O, lock, serialisation, damaged item).
      NothingWritten { cause: Arc<Error> },
      /// An intent was pending with part of it published. recovered: the worker replayed it and reloaded.
      PartiallyPublished { recovered: bool },
      /// An intent was pending with nothing published yet. recovered as above.
      RecoveryRequired { recovered: bool },
      /// The book cannot be read or recovery failed; only retry_recovery touches the disk again.
      Unrecoverable { cause: Arc<Error> },
  }

+ #[derive(Debug)]
  pub enum SessionError {
      /// The request was invalid; nothing changed (InvalidLocation, InvalidStructuralEdit, InvalidTitle, ...).
      Rejected(Error),
      /// The barrier flush or the structural write failed; memory and history are as before the call.
      Storage(StorageFailure),
  }

+ #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum Reconcile { KeepMine, ReloadAndReapply }                    // FR-26

+ #[derive(Debug)]
  pub enum Reconciled {
      KeptMine { retained: Vec<RetainedCopy> },
      Reapplied { conflicts: Vec<ChapterConflict> },
  }

+ #[derive(Debug)]
  pub struct ChapterConflict { pub chapter: Uuid, pub retained: RetainedCopy }   // disk text in the book, mine retained
```

**EditingSession**

| Signature | Mark | Contract | Errors |
|-----------|------|----------|--------|
| `open(library: Library, id: Uuid) -> Result<Self>` | ~ | Same signature; now uses `SystemClock` and starts the worker. | Those of `Library::load` (including `RecoveryRequired`); `Io` when the worker thread cannot be spawned. |
| `open_with_clock(library: Library, id: Uuid, clock: Arc<dyn Clock>) -> Result<Self>` | + | As `open` with an injected clock (tests, Milestone 6 if needed). | As `open`. |
| `book(&self) -> &OpenedBook` | - | Removed: the book is away during a flush (M5D-01). Replaced by the two accessors below. | — |
| `manuscript(&self) -> &Manuscript` | + | The live in-memory text, including unflushed edits; always readable, also after any failure (FR-24, FR-27). | — |
| `manifest(&self) -> &Manifest` | + | Chapter IDs, order and titles as the session last read them from its book. | — |
| `replace(&mut self, edit: TextEdit<'_>) -> Result<EditOutcome>` | ~ | Was `(start, end, &str) -> Result<Position>`. Applies and records in memory; never calls storage (FR-01). | `InvalidLocation`, `UnsupportedText`, `ProtectedContent`; on error nothing changes and the open group stays open. Never a storage error. |
| `replace_projected(&mut self, expected: &Projection, start: usize, end: usize, text: &str, source: EditSource) -> Result<EditOutcome>` | ~ | Was `-> Result<Position>` without `source`. Full projection check kept (M5D-17). | As `replace`, plus `StaleProjection`. |
| `replace_projected_batch(&mut self, expected: &Projection, edits: &[ProjectedEdit<'_>], source: EditSource) -> Result<EditOutcome>` | ~ | Was `-> Result<Option<Position>>`. One closed group of its own; an empty or net no-op batch is `Unchanged` and keeps redo. | As `replace_projected`; a rejected edit leaves nothing applied. |
| `begin_projected_group(&self, expected: &Projection) -> Result<ProjectedGroup>` | = | Unchanged signature. | `StaleProjection` (no "inactive session" case any more). |
| `commit_projected_group(&mut self, group: ProjectedGroup, source: EditSource) -> Result<EditOutcome>` | ~ | Was `-> Result<Option<Position>>` without `source`. | `StaleProjection` for an invalid, foreign or outdated group; nothing recorded. |
| `close_group(&mut self)` | + | Closes the open group (view change, FR-05). Idempotent. | — |
| `join_at_boundary(&mut self, key: BoundaryKey) -> Result<BoundaryOutcome, SessionError>` | + | Merges the untitled `removed` chapter into `retained` as one entry with caret at the join (FR-11), or a refusal with no change and no entry (FR-12). Closes the open group first. | `Rejected(InvalidLocation)` when the two chapters are not adjacent in this order; `Storage(..)` when the barrier or the merge write fails (memory and history unchanged). |
| `execute(&mut self, request: StructuralRequest) -> Result<Option<HistoryStep>, SessionError>` | ~ | Was `(StructuralCommand) -> Result<bool>`. Barrier, prepare, apply, record; `None` when the request changes nothing. | `Rejected` with the prepare errors (`InvalidLocation`, `InvalidTitle`, `InvalidStructuralEdit`, including deleting the last chapter, `ProtectedContent` and `DuplicateIdentifier` from `Body::merged`); `Storage(..)`. |
| `run_composite(&mut self, steps: Vec<CompositeStep>) -> Result<Option<HistoryStep>, SessionError>` | + | All steps as one entry and one Undo step (FR-07); `None` for an empty or net no-op list. | Any step's error; then every applied step is reverted and written back (FR-08, M5D-13). If the compensation itself fails: `Storage(..)` with memory restored and the session dirty, so the next flush rewrites the restored text. |
| `undo(&mut self) -> Result<Option<HistoryStep>, SessionError>` | ~ | Was `-> Result<bool>`. Closes the open group, then reverts the latest group; `None` when there is nothing to undo. Text-only entries never touch storage. | `Storage(..)` only for an entry with a structural step; the cursor does not move. |
| `redo(&mut self) -> Result<Option<HistoryStep>, SessionError>` | ~ | Was `-> Result<bool>`. Symmetric to `undo`. | As `undo`. |
| `can_undo(&self) -> bool`, `can_redo(&self) -> bool` | ~ | Same signatures; no longer false after a storage failure (FR-24). An open group is undoable. | — |
| `poll(&mut self) -> &FlushState` | + | Takes any finished reply, folds it back, and starts a due flush. Never blocks. | — (failures are in the returned state). |
| `next_flush_deadline(&self) -> Option<Instant>` | + | When the host must call `poll` next; `None` when clean, when retries are suspended (external change) or unrecoverable. | — |
| `flush_state(&self) -> &FlushState` | + | Clean, dirty (including while a flush runs) or failed with the outcome (FR-29). | — |
| `flush_and_wait(&mut self) -> Result<(), StorageFailure>` | + | Returns `Ok` only when every earlier edit is durable (FR-20); blocks on the in-flight job. Does not close the group. | The classified `StorageFailure`; the state becomes `Failed` with the same value. |
| `reconcile(&mut self, choice: Reconcile) -> Result<Option<Reconciled>, StorageFailure>` | + | Only in `Failed(ExternalChange)`; `Ok(None)` in any other state. Clears history on success (M5D-09). | `NothingWritten` or `Unrecoverable` when the reload or the retention fails; the in-memory prose and history are then unchanged. |
| `retry_recovery(&mut self) -> Result<(), StorageFailure>` | + | Runs `recover_pending` and a reload from the session thread; on success the state becomes `Dirty`. | `Unrecoverable` again, or another classified failure. |
| `requires_reopen(&self) -> bool` | ~ | Same signature; true only in `Failed(Unrecoverable)` (FR-27). | — |
| `close(self) -> Result<(), Box<(Self, StorageFailure)>>` | + | Closes the group, flushes and waits, stops the worker, drops the history (FR-05, FR-09). | The session itself is handed back with the failure, so no prose is dropped (M5D-18). |

**Storage additions** (crate-internal unless marked `pub`)

```rust
// storage/journal/text_flush.rs
+ pub(crate) fn Library::flush_manuscript(&self, opened: &mut OpenedBook, manuscript: &Manuscript,
                                          identify: &HashSet<Uuid>) -> Result<()>
  // save_manuscript with section identity only for the chapters in identify (M5D-06).
  // Errors: exactly those of save_manuscript (InvalidBook, InvalidStructuralEdit, ExternalChange,
  // RecoveryRequired, CorruptJournal, InvalidItem, DuplicateIdentifier, Serialization, Io).
  // Baseline verification runs first, as today (NFR-10).

// storage/journal/text_save.rs (decision site only)
~ pub(in crate::storage) enum SectionIdentity<'a> { Assign, Keep, AssignOnly(&'a HashSet<Uuid>) }
  // Copy is kept (a shared reference is Copy).

// storage/journal/progress.rs
+ pub(crate) struct PendingProgress { pub applied: usize, pub pending: usize, pub diverged: usize }
+ pub(crate) fn Library::pending_progress(&self, id: Uuid) -> Result<Option<PendingProgress>>
  // Read-only, under the book lock; None when nothing is pending. Uses replay's destination states.
  // Errors: CorruptJournal for an untrusted record (left in place), UnsupportedVersion, Io.

// storage/journal/unsaved.rs
+ pub fn Library::retain_unsaved(&self, opened: &OpenedBook, manuscript: &Manuscript)
      -> Result<Vec<RetainedCopy>>
  // Every chapter of manuscript that differs from opened is copied no-clobber into
  // conflicts/<fresh id>/manuscript/<chapter>.md, reason Diverged or NotApplied, then record.toml.
  // Never writes a chapter file, the manifest or the journal. Readable with the existing
  // retained_copies and read_retained.
  // Errors: InvalidStructuralEdit (chapter set differs from opened), CorruptJournal (conflicts is a
  // symlink or not a directory), ExternalChange (a retained path holds other bytes),
  // Serialization, Io.

// document/edit.rs
~ pub fn Body::merged(left: &Body, right: &Body) -> Result<Body>      // was -> Body, could panic
  // Errors: DuplicateIdentifier when the bodies share an anchor or placeholder;
  // ProtectedContent when right opens with a marked section (its mark cannot be carried yet, MR-20).
```

**Compile-time contract** (`flush_worker.rs`, production build)

```rust
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<FlushJob>();
    assert_send::<FlushReply>();
    assert_send::<OpenedBook>();
    assert_send::<Manuscript>();
    assert_send::<Library>();
    assert_send::<StorageFailure>();
};
// plus a compile_fail doctest on the same helper with std::rc::Rc<()> (FR-23 negative).
```

**Test-only contract** (`cfg(test)`, never in a shipped build)

- A manual clock implementing `Clock` (`advance(Duration)`), in `editing_session/tests.rs`.
- `FlushHooks { fail_at: Option<usize>, gate: Option<mpsc::Receiver<()>> }` attached to the next job by a test-only session method; the worker calls `fault::fail_at` on its own thread and waits on `gate` before writing.
- A per-thread counter of storage entry points (`Library::load`, `lock_book`) read by the recording tests.
- `testing::book_fixture::generate(spec: FixtureSpec) -> Result<Vec<ChapterText>, FixtureMismatch>` with `FixtureSpec { chapters, words_per_chapter, seed }`; refuses when the generated counts differ from the spec.

### 5.2 Data model changes

No on-disk change. `book.toml`, chapter files, item files, the journal intent and the retained-copy record of Milestone 4 are byte-for-byte unchanged in format; `RetentionReason` gains no value.

```
In-memory: EditingSession (private fields)
- failed: bool                                   (removed; replaced by state)
~ actions: VecDeque<Action>, cursor: usize      (moved into History; counts closed groups)
+ book: BookSlot                                 Home(OpenedBook) | Away | Lost
+ live: Manuscript                               the authoritative text, with unflushed edits
+ manifest: Manifest                             cache refreshed after structure, reload, reconcile
+ history: History                               closed groups, open group, cursor
+ identify: HashSet<Uuid>                        chapters to identify on the next flush
+ schedule: FlushSchedule                        last edit, first unflushed edit, retry, suspension
+ state: FlushState
+ worker: FlushWorker                            sender, reply receiver, join handle, generation
+ clock: Arc<dyn Clock>

In-memory: history entry (private)
~ Action::Text { before, after }                 now a Step inside an entry
~ Action::Structure(Box<StructuralCommand>)      now a Step inside an entry
+ Entry { steps: Vec<Step>, caret_before, caret_after, changes: Vec<ChapterChange>,
          kind: Typing | Deletion | Single, last_edit: Instant }

In-memory: worker messages (private)
+ FlushJob  { generation: u64, library: Library, book: OpenedBook, snapshot: Manuscript,
              identify: HashSet<Uuid>, hooks (test builds only) }
+ FlushReply { generation: u64, book: Option<OpenedBook>, snapshot: Manuscript,
               result: Result<(), StorageFailure> }

Migration: none (no persisted state changes)
Backfill:  no
Downtime:  none
```

Breaking API changes, all inside the workspace: `EditingSession::book` removed; `replace`, `replace_projected`, `replace_projected_batch`, `commit_projected_group`, `execute`, `undo`, `redo` change signatures; `Manuscript::replace` and `Body::merged` change return types. Consumers to update in the same branch: the session tests, the journal tests that call `Manuscript::replace` (about 31 call sites under `storage/`, a mechanical `.caret` access), `merge_change.rs`, and the smoke (§4.1). No consumer outside the repository exists.

### 5.3 Events / Messages (if applicable)

```
Event: FlushJob (session thread -> worker), over std::sync::mpsc::sync_channel(1)
Payload: { generation: u64, library: Library, book: OpenedBook, snapshot: Manuscript, identify: HashSet<Uuid> }
Producer: EditingSession (poll, flush_and_wait, structural barrier, close)
Consumers: flush worker (one per session)

Event: FlushReply (worker -> session thread), over std::sync::mpsc::channel()
Payload: { generation: u64, book: Option<OpenedBook>, snapshot: Manuscript, result: Result<(), StorageFailure> }
Producer: flush worker
Consumers: EditingSession (poll, flush_and_wait)

Ordering: global and trivially FIFO: the book travels with the job, so a second job cannot be sent
          before the reply returns. At most one job is in flight and none is queued (FR-18).
Idempotency: not required. The generation number is checked on receipt: a reply whose generation
             is not the one in flight is a programmer error, reported as Unrecoverable, never applied.
Shutdown: dropping the job sender ends the worker loop after the in-flight job; the session joins
          the thread. A disconnected reply channel (worker panic) sets Failed(Unrecoverable) with the
          book lost; the live manuscript stays readable and retry_recovery reloads the book.
```

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

The code deliverable has no UI surface, so no canon state IDs apply to EC-01 to EC-46. EC-47 to EC-50 cover the docs deliverable in canon vocabulary (§6.4 *Manuscript page*, tokens `page.pad-top`, `page.pad-bottom`, `type.chapter-head`).

**Empty states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | Undo or Redo with an empty history, or at either end of it. | `Ok(None)`; nothing changes; no storage call. |
| EC-02 | `flush_and_wait` or `poll` on a clean session. | `Ok(())` / `Clean` at once; no job is sent, no file is touched. |
| EC-03 | An edit that changes nothing (empty range, empty text; or a replacement equal to the selected text). | `EditOutcome::Unchanged`; no entry, redo kept, open group not closed, session stays clean (OQ-M5-06). |
| EC-04 | An empty projected batch, or a committed group whose net effect is nothing. | `Unchanged`; redo kept, as today. |
| EC-05 | Every chapter emptied by one selection that spans the whole book. | All chapters stay with their IDs and titles (OQ-02, FR-13); one entry; Undo restores the text; the flush writes every chapter whose bytes changed. |
| EC-06 | A book whose single chapter is empty: Backspace at offset 0, Delete at its end. | `Unchanged`: there is no neighbouring chapter, so no boundary key. |
| EC-07 | Backspace at the start of the first chapter, or Delete at the end of the last one. | `Unchanged` (no separator is covered). |
| EC-08 | `run_composite` with an empty step list. | `Ok(None)`; no barrier flush is forced. |
| EC-09 | `close` on a clean session with an empty history. | `Ok(())` without writing; the worker is joined. |

**Grouping and history**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-10 | Typing pauses exactly 1000 ms on the injected clock. | The group closes (inclusive boundary, OQ-M5-04); at 999 ms it extends. |
| EC-11 | "ab cd": typing a space. | The space joins the group of "ab"; "c" opens a new group (M5D-05); two Undo steps remove "cd" then "ab ". |
| EC-12 | The caret moves (the next typed scalar is not at the open group's caret). | The open group closes; the new edit opens a group. |
| EC-13 | A replacement holding a line feed typed in the middle of a chapter. | Its own group; a paragraph break inside the chapter; chapter count unchanged; no separator added or removed (FR-14). |
| EC-14 | A run of 30 Backspaces with less than 1 s between them, then typing. | One deletion group (M5D-05) and one typing group. |
| EC-15 | A paste immediately after typing. | Typing group closes; the paste is its own group even under 1 s. |
| EC-16 | Closing the 51st group. | The oldest closed group is evicted; exactly 50 closed groups remain, plus the open one if any (FR-02, OQ-M5-02). |
| EC-17 | A new edit after one or more Undo steps. | Redo branch truncated, as today; a following Redo returns `None`. |
| EC-18 | A rejected edit (invalid location, reserved character, protected content) while a group is open. | Error returned; nothing applied; the open group stays open and unchanged. |
| EC-19 | Undo while a typing group is open. | The group closes first and is undone as one step; the caret returned is the caret before its first edit. |

**Chapter boundaries (OQ-01, OQ-02)**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-20 | Backspace at the start of an untitled chapter (range = the one separator before it). | `BoundaryKey`; `join_at_boundary` merges into the previous chapter; one entry; caret at the old end of the previous chapter; Undo restores both chapters, IDs and texts (FR-11). |
| EC-21 | Delete at the end of a chapter whose next chapter is untitled. | Same key and same merge as EC-20 (OQ-M5-07). |
| EC-22 | The chapter that would be absorbed has a title. | `Refused(TitledChapter)`; nothing changes; no entry; no barrier flush is forced (the check reads the manifest cache first) (FR-12). |
| EC-23 | The absorbed chapter opens with a marked section, or the two bodies share an anchor or placeholder ID. | `Refused(MarkedSection)` for the first; `SessionError::Rejected(DuplicateIdentifier)` for the second; never a panic and never a dropped mark (FR-15). |
| EC-24 | A selection from inside chapter 1 to inside chapter 3, deleted or typed over. | Text removed, the replacement inserted in chapter 1, chapters 2 and 3 kept (chapter 2 emptied), titles kept; one group of its own (OQ-02, FR-13). |
| EC-25 | A selection that covers the separator plus text on either side, deleted. | Ordinary OQ-02 deletion, not a boundary key; boundaries kept. |
| EC-26 | Typing over exactly a separator (range = separator, non-empty text). | The text is inserted at the end of the first chapter; the separator stays (FR-14). |
| EC-27 | `join_at_boundary` with a key whose chapters are no longer adjacent (an earlier structural change). | `Rejected(InvalidLocation)`; nothing changes. |

**Error states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-28 | A chapter file changed outside Stesura before a flush. | `Failed(ExternalChange)`; no file written; prose and history intact; edits, Undo and Redo still accepted; automatic retries stop; an explicit `flush_and_wait` fails the same way (FR-25, FR-26, M5D-08). |
| EC-29 | Another `Library` handle of the same process wrote the book. | Detected at the next flush as EC-28 (OQ-M5-14). |
| EC-30 | A fault after staging, before any publish. | `RecoveryRequired { recovered: true }`; the worker replayed and reloaded; prose kept; the next flush writes the remaining difference and the state returns to `Clean` (FR-27, FR-28). |
| EC-31 | A fault after the first of two chapter files is published. | `PartiallyPublished { recovered: true }`, distinct from `NothingWritten`; afterwards both files hold the session's text (FR-25). |
| EC-32 | Replay finds a diverged destination (`KeptBoth`). | Treated as `ExternalChange`; the intended bytes are already in the conflicts area; the reconcile choices apply. |
| EC-33 | The manifest is deleted or unreadable when the flush or the reload runs. | `Unrecoverable`; `requires_reopen()` is true; `manuscript()` still returns every typed word; edits stay possible in memory; only `retry_recovery` reaches the disk (FR-27). |
| EC-34 | A store that fails on every write, over 10 debounce intervals. | At most one attempt per interval, the same outcome each time, no panic, prose in memory (FR-28). |
| EC-35 | A pending intent left by another process is found at flush time. | `RecoveryRequired` path of EC-30. |
| EC-36 | A structural command while the state is `Failed(..)`. | The barrier flush retries; on failure `SessionError::Storage` with the same outcome and no change; on success the command proceeds. |
| EC-37 | A composite whose structural step fails after its text steps were flushed. | Text steps reverted in memory and written back; disk, manuscript and history equal their state before the call (FR-08). If the write-back fails: `SessionError::Storage`, memory restored, session `Dirty`, next flush rewrites it. |
| EC-38 | *Keep my text* when the conflicts directory already holds a different file at the retained path. | `ExternalChange` from `retain_unsaved`; nothing is overwritten; prose and history unchanged; the author may choose again. |
| EC-39 | *Reload and reapply* when the external writer removed a chapter the session changed. | That chapter is a conflict: the session's text is retained, the book follows the disk; no text dropped (OQ-M5-09). |
| EC-40 | The worker thread panics (programmer error). | Reply channel disconnected; `Failed(Unrecoverable)`, book lost; live manuscript readable; `retry_recovery` reloads. The panic is not caught or hidden. |

**Concurrency**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-41 | Edits while a flush is held in progress (test gate, injected 500 ms write). | Each edit returns without waiting; p95 under 10 ms (NFR-02); at most one further flush, with the latest snapshot (FR-18). |
| EC-42 | Undo of a text group whose chapter is being written right now. | In memory only, no wait; the state stays `Dirty`; the next flush writes the undone text with section identity kept (M5D-06). |
| EC-43 | A structural command while a flush is in flight. | It waits for the reply (barrier), flushes any newer edits, then runs; the two writes never overlap (FR-21). |
| EC-44 | A section created by typing, flushed, then the same chapter edited before the reply arrives. | The edited chapter is not the snapshot's allocation, so it is not folded back and its new section gets its identity at the next flush; history states that are the snapshot's allocation are folded back. Recorded as a known identity churn for a section created during an in-flight flush; no section file is created for a bare section, so nothing is orphaned. |
| EC-45 | Typed text that creates a section, then Undo before any flush. | The chapter returns to its durable allocation; nothing is written for it; no identifier is assigned (FR-22). |
| EC-46 | The session is dropped without `close` while dirty. | `Drop` waits for the in-flight job and writes nothing more; unflushed edits are lost from disk. Documented as a caller contract in the Rustdoc of `EditingSession` and `close` (M5D-18); Milestone 6 must call `close`. |

**Docs deliverable** (canon vocabulary)

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-47 | §6.4 *Manuscript page*, new state *Empty chapter*. | Chapter head in `type.chapter-head`, then `page.pad-top`, one empty line, `page.pad-bottom` (FR-31). No new token ID. |
| EC-48 | Top spacing of the first chapter head on a sheet. | `page.pad-top` (70 px) and then the "4 em above" of `type.chapter-head`; "2 em below" unchanged (FR-32, OQ-M5-15). |
| EC-49 | Drop cap in the §6.4 anatomy. | Kept in the anatomy for the paginated page; a deferral note says the continuous editor does not draw it, marked with the canon's gap vocabulary and listed in §10 *Open points*; the icon's drop cap S in §3 is untouched (FR-33). |
| EC-50 | The docs branch diff. | Exactly `docs/canon/ui-design-bible.md` and `DEVELOPMENT.md`; draft PR into main; no merge, no `flatpak.yml` dispatch (FR-36). |

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

Conventions for every test below (no test code is written here, only the contract):
- All timing tests use the injected manual clock (M5D-03, NFR-09): zero wall-clock sleeps, zero timeouts that depend on real time.
- All data is synthetic (AGENTS.md section 2): Unicode fixtures include a combining sequence (e + U+0301), an astral scalar (U+1F600), a right-to-left word, U+00A0 and U+3000, and an empty chapter.
- Every failure-path test asserts "nothing changed" in the strongest available form: `Arc::ptr_eq` on every chapter of the manuscript, history length and cursor, and, where a library is involved, a byte-for-byte hash of the book directory tree.
- The tag [REG] marks a regression test for a latent issue found by the assessment (consolidated-inputs.md). The tag [REWRITE] marks one of the 38 existing session tests whose behaviour M5 deliberately reverses; it is rewritten, not deleted (OQ-M5-12, test-count rule in section 7.2, gate G-01).

**grouping.rs (pure rule of M5D-05)**

- [ ] `grouping::decide` — typing contiguous with the open group's caret extends it at gaps of 0 ms and 999 ms; at exactly 1000 ms and at 1001 ms it closes the group (inclusive boundary, OQ-M5-04). (FR-03, FR-04, EC-10)
- [ ] `grouping::decide` — failure path: a typed scalar one position left or right of the group's caret, or in another chapter at the same offset, closes the group and opens a new one. (EC-12)
- [ ] `grouping::decide` — a change of kind (typing then deletion, deletion then typing) closes the group even at gap 0 ms. (FR-03)
- [ ] `grouping::decide` — typing "ab cd": the space joins the group of "ab"; "c" opens a new group; the same for U+00A0 and U+3000 as the word-ending scalar (definition pending, OQ-M5-23); a tab and a line feed are covered by their own rows. (EC-11, FR-03)
- [ ] `grouping::decide` — a replacement holding a line feed, a paste (`EditSource::Paste`) of a single scalar, and typing over a non-empty selection are each a group of their own even at gap 0 ms; the next typed scalar opens a new group (negative: it does not extend the paste group). (FR-03, EC-13, EC-15)
- [ ] `grouping::decide` — a run of 30 single-scalar deletions each less than 1000 ms apart is one deletion group; a deletion after a 1000 ms gap, and a deletion of a multi-scalar range, each open a group of their own. (EC-14, R-03)
- [ ] `grouping::decide` — contiguity is counted in Unicode scalars: after typing U+1F600 and then "a" at the next scalar offset the group extends; after a combining mark typed at the wrong scalar offset it closes (guards against UTF-16 or grapheme arithmetic). (FR-03)
- [ ] `grouping::decide` — the function reads no clock and no global: the same inputs give the same answer on repeated calls and on two threads. (NFR-09)

**history.rs**

- [ ] `History::close` — exactly 50 closed groups: no eviction; closing the 51st evicts the oldest and leaves 50; the open group does not count until it closes. (FR-02, EC-16, M5D-04, OQ-M5-02)
- [ ] `History` — the limit counts groups, not keystrokes: 500 keystrokes forming 40 groups give exactly 40 Undo steps then `None`. [REWRITE] `mixed_history_retains_exactly_the_latest_fifty_actions`. (FR-02, R-03)
- [ ] `History::undo` / `redo` — on an empty history, at the oldest end and at the newest end both return `None` and move no cursor. (EC-01, FR-06)
- [ ] `History::record` — a new entry after one or more Undo steps truncates the redo branch; a following Redo returns `None`. (EC-17)
- [ ] `History` — an `Unchanged` edit and an empty or net no-op projected batch create no entry, keep the redo branch and do not close the open group. (EC-03, EC-04, OQ-M5-06) [REWRITE] `noops_preserve_redo_and_new_text_discards_structural_redo`, `empty_and_net_noop_batches_preserve_redo`, `invalid_and_noop_text_edits_add_no_history`.
- [ ] `History` — `can_undo` is true while a group is open; `can_redo` is true only after an Undo; neither depends on any storage state. [REWRITE] `history_availability_tracks_branching_and_storage_failure`. (FR-24)
- [ ] `History::close_group` — idempotent: two calls create one entry; with no open group it creates no empty entry. (FR-05)
- [ ] `History` — a rejected edit while a group is open leaves the group's contents, caret and last-edit time unchanged. (EC-18)
- [ ] `History::undo` with an open group — closes the group first and undoes it as one step; the caret returned is the caret before the group's first edit. (EC-19, FR-06)
- [ ] `History` — an entry with two text steps and one structural step is one entry; Undo reverts the steps in reverse order and Redo replays them in order. (FR-07)
- [ ] `History` eviction — the evicted group's chapter allocations are released: a `Weak` to a chapter held only by the oldest group is dead after the 51st close; chapters shared with newer groups stay alive. (NFR-03)
- [ ] `History::fold_back` — every history state and the live manuscript that holds the same allocation as a saved chapter is replaced by the saved chapter (checked across all 50 states); a chapter edited after the snapshot, and chapters the save did not change, are not replaced; the call is idempotent. (FR-22, M5D-06, EC-44)
- [ ] `History::drop` / close — after close the history holds no entry and no chapter allocation; a new history is empty. (FR-09)

**change_report.rs**

- [ ] `ChangeReport` of a one-chapter replacement — 3 scalars replaced by 5 yields exactly one `ChapterChange` (chapter UUID, old range of 3, new length 5) and `structure_changed == false`. (FR-10)
- [ ] `ChangeReport` — ranges are scalar offsets, checked with "e" plus U+0301, U+1F600 and a right-to-left word in the replaced text, never bytes or graphemes. (FR-10, FR-06)
- [ ] `ChangeReport` — an edit that changes nothing yields an empty `chapters` list (negative). (FR-10, EC-03)
- [ ] `ChangeReport` — a cross-chapter edit lists each touched chapter in application order with ranges in the coordinates left by the previous entry. (FR-10, FR-13)
- [ ] `ChangeReport::invert` — property test with a seeded generator (no new crate): for 200 random edit sequences, applying an edit and then the inverted report returns the original text and the original chapter lengths. (FR-06, FR-10)
- [ ] `ChangeReport` structure flag — true for merge, split, delete, reorder and rename; false for any text edit (negative). (FR-10)
- [ ] `HistoryStep` place — Undo of a merge names the restored chapter UUID and a range starting at scalar 0 of it, with non-ASCII text in the chapter; Undo of a zero-length insertion at the end of a chapter gives an empty range at that offset. (FR-06)

**manuscript.rs (replace, separator_only, replace_shared)**

- [ ] `Manuscript::replace` — returns `ReplaceOutcome` whose caret equals the former `Position` result and whose changes equal the touched chapters; untouched chapters stay the same allocation (`Arc::ptr_eq`), so recording costs O(touched chapters). (FR-10, NFR-01, M5D-17)
- [ ] `Manuscript::replace` — atomicity table, one case per row, each leaving every chapter `ptr_eq` to before: unknown chapter UUID, offset beyond the chapter, start after end, replacement with U+FFFC, with a carriage return, with NUL, a selection reaching an unknown block or inline (`UnsupportedText`), and protected content (`ProtectedContent`). Error messages carry no replacement text and no path. (EC-18, security-baseline input validation)
- [ ] `Manuscript::replace` — a selection from inside chapter 1 to inside chapter 3, deleted and typed over: the selected text goes, the replacement lands in chapter 1, chapters 2 and 3 and all titles stay, chapter 2 is emptied. (EC-24, FR-13, OQ-02)
- [ ] `Manuscript::replace` — a selection over three or more chapters that include section markers: result is `Ok` with every chapter kept, or a typed error; never a panic and no chapter lost (behaviour of sections wholly inside the range: OQ-M5-29). (FR-13, baseline gap)
- [ ] `Manuscript::replace` — one selection covering every chapter leaves all chapters in place, empty, with IDs and titles; a second edit on the all-empty book does not panic. (EC-05, FR-13)
- [ ] `Manuscript::replace` — a replacement holding a line feed typed mid-chapter creates a paragraph break, the chapter count is unchanged and no separator is added (negative). (EC-13, FR-14)
- [ ] `Manuscript::replace` — typing over exactly the separator range inserts at the end of the first chapter and the separator stays; deleting exactly the separator through `replace` changes nothing. (EC-26, FR-14)
- [ ] `Manuscript::separator_only` — `Some((previous, next))` for end-of-chapter to start-of-next; `None` for a one-chapter book, start of the first chapter, end of the last, a range covering the separator plus text on either side, a range inside one chapter, and non-adjacent chapters. (EC-06, EC-07, EC-25)
- [ ] `Manuscript::replace_shared` — replaces only the chapter that is the same allocation as `from`; a structurally equal but different allocation, and an unknown allocation, change nothing. (FR-22, M5D-06)
- [ ] `Manuscript::replace` — [REWRITE] the existing boundary test that asserts a silent no-op is replaced by an assertion that `separator_only` reports the key and `replace` still leaves text untouched. [REG] silent no-op indistinguishable from success. (FR-11, FR-12)

**document/edit.rs (Body::merged) and ChapterMerge**

- [ ] `Body::merged` — bodies sharing an anchor identifier return `Err(DuplicateIdentifier)`; the same for a shared placeholder identifier; the test passes the identifiers on purpose and must not panic. [REG] `.expect` on a data-dependent invariant. (FR-15, EC-23)
- [ ] `Body::merged` — a right body that opens with a marked section returns `ProtectedContent` (the mark would be lost); a right body that opens with an unmarked section merges and keeps the left body's marked first section byte-equal. [REG] dropped first-section marker. (FR-15)
- [ ] `Body::merged` — empty left, empty right, both empty and non-ASCII text all merge or refuse with a typed result; the visible length of a successful merge equals the sum of the two plus the paragraph join the design defines. (FR-15)
- [ ] `ChapterMerge::prepare` — propagates the `Result` of `Body::merged` and refuses instead of losing a mark; a titled second chapter is still refused as today. (FR-15, FR-12)

**boundary.rs (decision of M5D-10)**

- [ ] `boundary::decide` — an untitled absorbed chapter may join; a titled one gives `TitledChapter`; one that opens with a marked section gives `MarkedSection`; an untitled absorbed chapter after a titled retained chapter joins and keeps the retained title. (FR-11, FR-12, OQ-M5-07)
- [ ] `boundary::decide` — both titled and marked give one deterministic refusal (precedence pending, OQ-M5-29). (FR-12)
- [ ] `boundary::decide` — a key whose chapters are not adjacent in this order, reversed, equal or unknown gives `InvalidLocation` and no change. (EC-27)
- [ ] `boundary::decide` — reads only the manifest cache and the first block of the absorbed chapter: it calls no storage entry point (per-thread counter stays 0). (EC-22)

**clock.rs**

- [ ] `SystemClock` / manual clock — `SystemClock::now` never decreases over 1,000 calls; the manual clock advances by exactly the given `Duration`, including zero; both are `Send + Sync` as `Arc<dyn Clock>`. (NFR-09, FR-04)
- [ ] session sources — static check: `Instant::now` and `SystemTime` appear nowhere in `editing_session/` except `clock.rs`. (M5D-03, NFR-09)

**flush_schedule.rs (pure debounce policy)**

- [ ] `FlushSchedule` — one edit: due at 800 ms after it, not at 799 ms; a second edit at 700 ms moves the due time to 1500 ms. (FR-16)
- [ ] `FlushSchedule` — continuous edits every 200 ms for 6 s: the flush is due no later than 5000 ms after the first unflushed edit; checked at 4999 ms and 5000 ms (inclusive, OQ-M5-32); the unflushed window never exceeds 5 s. (FR-16, NFR-05)
- [ ] `FlushSchedule` — edits made after a flush starts open a new first-unflushed timer; they do not shorten or extend the running flush. (FR-18)
- [ ] `FlushSchedule` — after a failure the retry is due 800 ms later and every 800 ms after; over 10 intervals on a failing store exactly 10 attempts are due, never two in one interval. (FR-28, EC-34, M5D-08)
- [ ] `FlushSchedule` — after `ExternalChange` the next deadline is `None` until a reconcile; after `Unrecoverable` it is `None` until `retry_recovery`; a clean session has no deadline. (M5D-08, EC-02)
- [ ] `FlushSchedule` — a clock jump of a very large `Duration` neither overflows nor panics. (NFR-09, failure path)

**failure.rs (classification of M5D-07)**

- [ ] `StorageFailure::classify` — table test, one row per outcome: no intent pending and nothing published gives `NothingWritten`; `ExternalChange` before staging gives `ExternalChange`; intent pending with a destination already holding its after text gives `PartiallyPublished`; intent pending with nothing published gives `RecoveryRequired`; unreadable manifest or failed recovery gives `Unrecoverable`. The `recovered` flag follows the worker's replay result. (FR-25, EC-30, EC-31, EC-33)
- [ ] `StorageFailure::classify` — a replay that kept both versions (`KeptBoth`) gives `ExternalChange`, and an `Error` variant the table does not name gives `NothingWritten` without a panic. (EC-32)
- [ ] `StorageFailure` — `Clone` shares the cause (`Arc::ptr_eq`); all five variants are distinct under `PartialEq`-style matching in an exhaustive `match` (adding a variant breaks the test build). (FR-25, M5D-12)
- [ ] `StorageFailure` and `SessionError` text — neither `Display` (if provided) nor the user-facing mapping contains the library path, a chapter file name or typed prose; the full cause stays only in the debug output. (security-baseline error exposure, OQ-M5-31)

**flush_worker.rs**

- [ ] Send assertions — the production build compiles `assert_send` for `FlushJob`, `FlushReply`, `OpenedBook`, `Manuscript`, `Library` and `StorageFailure`; a `compile_fail` doctest on the same helper with `Rc<()>` fails to compile and so passes as a doctest. The doctest must use `compile_fail`, never `ignore` (CI requires zero ignored tests). (FR-23, M5D-14)
- [ ] `FlushWorker` — a reply whose generation is not the one in flight is reported as `Unrecoverable` and never applied to the session. (section 5.3)
- [ ] `FlushWorker` — a panic in the worker (test hook that panics) disconnects the reply channel: the next `poll` gives `Failed(Unrecoverable)`, the book slot is `Lost`, `manuscript()` is still readable; the panic is not swallowed (the join result is the panic payload). (EC-40)
- [ ] `FlushWorker` — channel capacity is 1: a second job sent before the reply returns is a programmer error that is detected, not queued. (FR-18, section 5.3)
- [ ] `FlushWorker` shutdown — dropping the job sender ends the loop after the in-flight job and the join returns; no thread remains (checked through the join handle). (M5D-18)
- [ ] Test hooks — `FlushHooks` and the gate exist only under `cfg(test)`: `cargo build --locked -p stesura-core` compiles with the hooks absent and `rg FlushHooks` outside `cfg(test)` finds nothing. (M5D-15, NFR-10)

**fault seam (storage/journal/fault.rs) [REG]**

- [ ] `fault::fail_at` — a plan armed on the session thread does not fire on the worker thread (proves the seam is thread-local and that the matrix arms it on the worker through hooks); a plan armed through `FlushHooks` fires on the worker and not on the test thread. [REG] thread-local seams hide off-thread faults. (M5D-15, NFR-04)

**reconcile.rs (plan of M5D-09)**

- [ ] `reconcile::plan` — per chapter UUID: changed only by the session gives take mine; changed only on disk gives take theirs; changed by both gives a conflict (disk text in the book, session text retained); changed by neither gives nothing; both changed to identical bytes gives no conflict. (FR-26, OQ-M5-09)
- [ ] `reconcile::plan` — a chapter the disk no longer has and the session changed is a conflict with the session text retained and none dropped; a chapter the disk added is reported in the plan without panicking (behaviour pending, OQ-M5-27). (EC-39)
- [ ] `reconcile::plan` — scale: 100 chapters with 10 conflicting chapters yields exactly 10 conflicts; every session-changed chapter appears in exactly one of mine, conflict or identical. (FR-26, NFR-04)
- [ ] `reconcile` keep-my-text sequencing — retained set equals every chapter the session changed since the last durable state; the retention reason is `Diverged` when the disk holds a third text and `NotApplied` when it still holds the session baseline. (FR-26, M5D-09)

**storage additions**

- [ ] `SectionIdentity::AssignOnly` — only chapters named in the set receive section identifiers; other chapters keep theirs and get none; an empty set behaves as `Keep`; `Assign` and `Keep` behave as before (existing tests unchanged). (FR-22, M5D-06)
- [ ] `Library::flush_manuscript` — one edit in one of 100 chapters rewrites exactly one chapter file (counted publish steps and unchanged inode and modification time of the other 99); an unchanged manuscript writes nothing and creates no journal intent (negative). (FR-19, NFR-06)
- [ ] `Library::flush_manuscript` — baseline verification still runs first: a chapter changed on disk gives `ExternalChange` with no byte written; a chapter set that differs from the book gives `InvalidStructuralEdit`; a pending intent gives `RecoveryRequired`. (NFR-10, FR-25)
- [ ] `Library::pending_progress` — `None` when nothing is pending; correct `applied`, `pending` and `diverged` counts for a fault after staging, after the first of two publishes, and after both; read-only (tree hash and modification times unchanged, pending intent still present); an untrusted record gives `CorruptJournal` and is left in place; an unknown version gives `UnsupportedVersion`. (M5D-07, FR-25)
- [ ] `Library::retain_unsaved` — copies every differing chapter into `conflicts/<id>/manuscript/<chapter>.md` plus `record.toml` and nothing else: the tree outside `conflicts/` is byte-identical; a chapter set that differs from the opened book gives `InvalidStructuralEdit`; `conflicts` as a symlink or a file gives `CorruptJournal` and is not followed; an existing different file at the retained path gives `ExternalChange` and is not overwritten; the copies read back through `retained_copies` and `read_retained` with Unicode text intact. (FR-26, EC-38, security-baseline path safety)
- [ ] test-only storage counter — `Library::load` and `lock_book` increment a per-thread counter; calls made on the worker thread do not move the session thread's counter. (NFR-01, FR-01)

**book_fixture generator**

- [ ] `book_fixture::generate` — the same seed gives byte-identical chapters; another seed gives different text with identical word and chapter counts; the NFR-01 spec yields exactly 100 chapters and 150,000 words, the NFR-02 spec 100 chapters and 200,000 words. (FR-30)
- [ ] `book_fixture::generate` — a spec whose counts cannot be met returns `FixtureMismatch` and no fixture (negative); the moved generator leaves `markdown/performance.rs` assertions and numbers unchanged. (FR-30)

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

Integration here means the session with a real `Library` on a temporary directory and its real worker thread, never a mock of storage (a mocked store hid divergence in earlier milestones). Concurrency is made deterministic with the gate hook and the manual clock; no test sleeps. Contract conformance for each public item of section 5.1 is checked by one `api_contract` test file that builds a value of every variant and matches every enum exhaustively, so a signature or variant change breaks the build. The integration points are the `EditingSession` public API (there are no HTTP endpoints), the worker channel, storage, the smoke and the contract gates.

**Recording path (EditingSession and storage counter)**

- [ ] `replace` on the NFR-01 fixture — a character typed mid-book returns `Applied` with caret and one-entry report and the per-thread storage counter is 0; 50 consecutive edits keep it at 0 and the unflushed-edit count equals 50. [REWRITE] session tests that assert a file changed right after an edit now call `flush_and_wait` first. (FR-01, NFR-01, EC-03)
- [ ] `replace` error contract — invalid location, U+FFFC, carriage return, NUL, protected content: `Err` of the validation kind only, never a storage error, nothing applied, open group unchanged, counter 0, no history entry. (FR-01, EC-18, security-baseline input validation)
- [ ] `replace`, `replace_projected`, `replace_projected_batch`, `commit_projected_group` — each returns the `EditOutcome` of section 5.1 on success and on no-op (`Unchanged`, redo kept); `StaleProjection` for a reordered-identical-chapters projection, a foreign group and an outdated group. [REWRITE] `projected_*`, `staged_group_*`, `stale_projection_*`. (FR-10, FR-02, M5D-17)
- [ ] two views, one session — view A records an edit, view B (the same session handle through the host) calls Undo and receives the step; there is one history; a view change is `close_group` plus `flush_and_wait` and creates no empty entry when nothing is open. (FR-09, FR-05)
- [ ] `open`, `open_with_clock`, `manifest` — both open paths start the worker and read the same book; a book with a pending intent fails with `RecoveryRequired` (from `Library::load`) and starts no worker; a corrupt manifest gives the load error; `manifest()` reflects chapter IDs, order and titles and is refreshed after `execute`, reload and `reconcile`, and the removed `book()` accessor is not used by any caller (the smoke compiles). (section 5.1, FR-09, EC-33)
- [ ] `close` then `open` — after `close` the history is gone; a new session on the same book has an empty history and the flushed text; no history file exists on disk (negative). (FR-09, EC-09)

**Debounce, flush and durability**

- [ ] edit then `poll` on the manual clock — nothing is sent at 799 ms; at 800 ms exactly one job runs and `next_flush_deadline` matches the schedule at every step; a host that wakes at the deadline gets a flush. (FR-16, M5D-02)
- [ ] continuous typing — an edit every 200 ms for 6 s on the manual clock: a flush starts no later than 5000 ms after the first unflushed edit and the unflushed window never exceeds 5 s. (FR-16, NFR-05)
- [ ] `flush_and_wait` — returns `Ok` only when durable: a second `Library` handle reading the book sees the edit; a new session shows it; after a failure it returns the typed `StorageFailure` with prose still in memory (negative). (FR-20, FR-24)
- [ ] changed-files-only — on the 100-chapter fixture, one edit in chapter 40 rewrites exactly one chapter file; an edit in chapters 3 and 77 rewrites exactly two; no edit since the last flush writes nothing and sends no job. (FR-19, NFR-06, EC-02)
- [ ] clean session — `poll`, `flush_and_wait`, `close` on a clean session return at once with no job, no file touched and the worker joined. (EC-02, EC-09)
- [ ] edits during a gated flush — with the write held by the gate, 20 edits return while the gate is closed, recorded on the test thread while the write runs on a different thread (thread ids compared); releasing the gate gives `Clean` or `Dirty` as the edits dictate, with no deadlock on `close`. (FR-17, EC-41)
- [ ] coalescing — 10 further edits during a gated flush then release: exactly one more flush runs with the latest snapshot; the journal shows two intents in total and no intermediate text on disk. (FR-18)
- [ ] `poll` never blocks — while a job is gated, 1,000 calls to `poll` and `flush_state` return without waiting for the gate. (FR-17)
- [ ] serialisation — Undo of a text group during a gated flush completes in memory with no wait, the state stays `Dirty`, and the next flush writes the undone text; Redo likewise. (FR-21, EC-42)
- [ ] serialisation — a structural command during a gated flush waits for the reply (the gate is released from a helper thread), flushes newer edits, then runs; the recorded write intervals of the worker and the structural write never overlap. (FR-21, EC-43, M5D-11)
- [ ] section identity fold-back — typed text that creates a section, flushed, then Undo and Redo: persisted bytes after the next flush equal the bytes of the first flush and the section holds one identifier. (FR-22, M5D-06)
- [ ] section identity, negative — typed section then Undo before any flush: the flush writes nothing for that chapter and no identifier is assigned; a chapter edited while a flush is in flight keeps an unidentified new section until the next flush (recorded identity churn, nothing orphaned). (EC-44, EC-45)
- [ ] orphan section file — [REWRITE] `a_section_file_copied_by_an_edit_is_an_orphan_after_undo` keeps asserting the documented MR-12 orphan; it is not fixed here. (OQ-M5-13)
- [ ] `close` — closes the group, flushes and waits, joins the worker; on a failing store it returns the session and the failure with every typed word still in `manuscript()`; `Drop` of a dirty session waits for the in-flight job, starts no write and does not panic. (FR-09, FR-20, EC-46, M5D-18)
- [ ] worker death — a hook that panics in the worker: the session reports `Failed(Unrecoverable)`, `manuscript()` still holds all prose, edits are accepted in memory and `retry_recovery` reloads the book. (EC-40)

**Failure handling (MC-02, R-12)**

- [ ] fault matrix — for a two-chapter flush, `fail_at(n)` is armed on the worker for every write index n from the first staging write to the last clearing write, run twice (no edit during the flush, and one more edit during the gated flush). For every run: the outcome is one of the five `StorageFailure` kinds, the session accepts a further edit, and every typed word is in memory or on disk (100 percent; zero losses). (NFR-04, FR-24, FR-25)
- [ ] `NothingWritten` — a write failure before staging: no file changed, state `Failed(NothingWritten)`, the next debounce retry at 800 ms succeeds once the fault clears and the state returns to `Clean` without reopening. (FR-25, FR-28)
- [ ] `RecoveryRequired` — a fault after staging and before any publish: the worker replays the pending intent and reloads (`recovered: true`), prose kept, the next flush writes the remaining difference and the state returns to `Clean`. [REWRITE] `a_failed_write_is_typed_and_requires_reopen`. (EC-30, FR-27, FR-28)
- [ ] `PartiallyPublished` — a fault after the first of two chapter files is published: distinct from `NothingWritten`, names the recovery, afterwards both files hold the session text. (EC-31, FR-25)
- [ ] pending intent from another process — a pre-existing intent found at flush time follows the `RecoveryRequired` path. (EC-35)
- [ ] `ExternalChange` — chapter 2 changed on disk before a flush: no file written, `Failed(ExternalChange)`, prose and history intact, edits, Undo and Redo still accepted, automatic retries stop (`next_flush_deadline` is `None`), and an explicit `flush_and_wait` fails the same way and never overwrites the external bytes. [REWRITE] `storage_conflict_blocks_further_history_until_reopen`, `a_change_behind_the_session_invalidates_it`. (EC-28, FR-26, M5D-08)
- [ ] external change by another `Library` handle of the same process — detected at the next flush as `ExternalChange`. [REWRITE] `change_through_a_clone_conflicts_with_the_live_session`, `second_of_two_independently_opened_libraries_conflicts`. (EC-29, OQ-M5-14)
- [ ] external structure change — a chapter file deleted, added or the manifest order changed on disk: flush gives `ExternalChange` or `Unrecoverable` (as the manifest is readable or not), never a panic, prose kept (outcome for an added chapter pending, OQ-M5-27). [REWRITE] `out_of_band_structure_change_blocks_execute_and_undo`. (EC-28, EC-33)
- [ ] diverged replay — replay that keeps both versions is reported as `ExternalChange` and the intended bytes are in the conflicts area. (EC-32)
- [ ] `Unrecoverable` — manifest deleted: `requires_reopen()` is true, `manuscript()` returns every typed word, edits still accepted, only `retry_recovery` touches the disk; after the manifest is restored `retry_recovery` gives `Dirty` and the next flush `Clean`. This is the only case where `requires_reopen()` is true. (EC-33, FR-27)
- [ ] relentless failure — a store that fails every write over 10 debounce intervals: at most one attempt per interval, the same outcome each time, no panic, prose in memory, `can_undo` still true. (EC-34, FR-28, FR-24)
- [ ] flush state — `flush_state` reads `Clean`, `Dirty` (also while a job runs) and `Failed(outcome)` correctly after each step of the scenarios above, with no extra call needed to learn the outcome. (FR-29)
- [ ] 20 edits then a failing flush — all 20 are in memory and in history, Undo works, a 21st edit is accepted (negative: no sticky poisoned flag). [REWRITE] `failed_inverse_changes_nothing_and_requires_reopen`, `redo_after_an_external_change_fails_and_requires_reopening`. [REG] poisoned session. (FR-24, R-12)

**Reconcile**

- [ ] `reconcile(KeepMine)` after `ExternalChange` — the session chapters go into `conflicts/` with the right retention reason, the externally changed file keeps its bytes, the book reloads and history is cleared; the result lists the retained copies. (FR-26, EC-28, OQ-M5-26)
- [ ] `reconcile(KeepMine)` with a different file already at the retained path — `ExternalChange`, nothing overwritten, prose and history unchanged, the author may choose again. (EC-38)
- [ ] `reconcile(ReloadAndReapply)` — session-only changes are reapplied, disk-only changes are taken, a chapter both changed keeps the disk text in the book and the session text in `conflicts/` as a typed `ChapterConflict`; no text is dropped; history is cleared. (FR-26, M5D-09)
- [ ] `reconcile(ReloadAndReapply)` where the writer removed a chapter the session changed — that chapter is a conflict, the session text retained, the book follows the disk. (EC-39)
- [ ] `reconcile` in a state other than `Failed(ExternalChange)` returns `Ok(None)` and touches nothing; when the reload or retention fails it returns `NothingWritten` or `Unrecoverable` with prose and history unchanged. (FR-26)
- [ ] retry without choosing — the flush fails again with the same outcome and the external bytes are untouched. (FR-26)

**Chapter boundary (OQ-01, OQ-02)**

- [ ] Backspace at the start of an untitled chapter — `replace` gives `BoundaryKey`; `join_at_boundary` gives `Joined` with the caret at the old end of the previous chapter, one history entry, the texts joined; one Undo restores both chapters with their UUIDs and texts; Redo merges again. (FR-11, EC-20)
- [ ] Delete at the end of a chapter whose next chapter is untitled — same key, same result as the Backspace case. (FR-11, EC-21, OQ-M5-07)
- [ ] titled absorbed chapter — `Refused(TitledChapter)`: manuscript, files and history unchanged, no job sent and no barrier flush (storage counter and worker job count stay 0). (FR-12, EC-22)
- [ ] marked first section and shared identifiers — `Refused(MarkedSection)` for a marked first section; `Rejected(DuplicateIdentifier)` through `execute(Merge)` for shared anchors; no panic, no dropped mark. (FR-15, EC-23)
- [ ] no neighbour — Backspace at offset 0 of the first chapter, Delete at the end of the last, and either key in a one-chapter empty book all give `Unchanged` (negative). (EC-06, EC-07, FR-11)
- [ ] `join_at_boundary` with a stale key (chapters no longer adjacent after a structural change) — `Rejected(InvalidLocation)`, nothing changes. (EC-27)
- [ ] cross-chapter selection through the session — delete and type-over of a selection from chapter 1 to chapter 3: boundaries and titles kept, one group of its own, one Undo restores, the flush writes only the changed chapters; a selection of separator plus text is an ordinary deletion and not a key. (EC-24, EC-25, EC-05, FR-13)
- [ ] virtual newline — across every edit above the separator count between chapters equals chapters minus one before and after (FR-14 negative: no edit removes or adds it). (FR-14, EC-26)

**Composite and structural commands**

- [ ] `run_composite` text plus split — one entry; one Undo restores text and structure; one Redo reapplies both. (FR-07)
- [ ] `run_composite` failure at each step index (fault injected on the structural step and on the write-back) — manuscript, history length and tree hash of the book are equal to the state before the call and the error is a typed `SessionError`; with a fault on the compensation write-back it returns `Storage`, memory restored, session `Dirty`, and the next flush rewrites it. (FR-08, EC-37)
- [ ] `run_composite` first text step invalid (U+FFFC) — nothing applied, history unchanged; an empty step list returns `Ok(None)` with no barrier flush forced. (FR-08, EC-08, FR-07 negative)
- [ ] `execute` for each `StructuralRequest` (rename, reorder, delete, split, merge) — barrier flush first, one entry, `Some(HistoryStep)`; a request that changes nothing gives `None`; deleting the last chapter, an invalid title (with control characters) and an invalid offset give `Rejected` with nothing changed. [REWRITE] `mixed_structural_commands_undo_and_redo_in_order`, `text_and_structure_share_one_chronological_history`, `deletion_undo_redo_restores_chapter_and_rejects_tampered_archive`. (FR-07, FR-13, M5D-11)
- [ ] structural command with an open typing group — the group closes first; Undo reverts the structural step, a second Undo the typing. (FR-05)
- [ ] structural command while `Failed(..)` — the barrier flush retries; on failure `SessionError::Storage` with the same outcome and no change; on success the command proceeds. (EC-36)
- [ ] Undo and Redo of an entry with a structural step under a storage failure — `Storage(..)`, the cursor does not move, memory and history are as before; a text-only entry never calls storage. (FR-24, FR-06)
- [ ] a request prepared for another book is rejected. [REWRITE] `command_prepared_for_another_book_is_rejected`. (FR-08)

**Undo and Redo contract**

- [ ] Undo of an edit in chapter 3 at scalar offset 12 after the caret moved elsewhere — result caret is chapter 3 offset 12 and place is chapter 3 with the reverted scalar range; Redo returns the caret after the replayed text, with non-ASCII text in the chapter. (FR-06)
- [ ] Undo with an empty history and at the oldest end — `Ok(None)`, no storage call. (EC-01, FR-06)
- [ ] Undo of a merge — place names the restored chapter UUID at offset 0. (FR-06)
- [ ] change report of Undo and Redo — the Undo report is the inverse and the Redo report the forward list of the entry, applied to a mirror of the manuscript they reproduce `manuscript()` exactly. (FR-10)

**Application smoke**

- [ ] `src/ui/smoke/projected_group.rs` — after the three call sites change to `session.manuscript()`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` stdout is identical to `tests/golden/smoke-en.txt`. (section 4.1, MC-01)

**Measurement (MC-03)**

- [ ] recording latency — 1,000 edits at seeded random positions on the NFR-01 fixture, p50, p95 and p99 recorded; the assertion in measure mode is p95 below 10 ms with the storage counter at 0. (FR-30, NFR-01)
- [ ] recording during a flush — the same with a gated flush holding a 500 ms injected write: p95 below 10 ms. (NFR-02, FR-17)
- [ ] flush cost — one-edit flush and ten-edit flush on both fixtures; the cost of `replace_projected` (full projection check) is recorded beside `replace`. (FR-30, M5D-17)
- [ ] memory — resident-set delta from `/proc/self/statm` with one test thread for 50 groups on the NFR-02 fixture against an empty history; provisional ceiling 64 MiB (OQ-M5-10); the deterministic companion assertion counts the chapter allocations held only by history and fails when it exceeds the touched-chapter bound. (NFR-03, FR-30)
- [ ] measurement refusal — a fixture whose counts differ from its definition makes the measurement refuse to record (negative). (FR-30)
- [ ] policy: because CI requires zero ignored tests, these tests are ordinary tests that always run their correctness assertions (counts, zero storage calls) and apply timing and memory thresholds only when `STESURA_MEASURE=1` and the profile is release; see OQ-M5-24. (NFR-09)

**Contract gates (CI and static)**

- [ ] G-01 test floor — the list of tests of `cargo test --locked -p stesura-core --no-default-features -- --list` has at least as many entries after the change as before (38 session tests are moved or rewritten, none deleted, and every rewritten test is named in the plan with its replacement); the counted "passed" in CI stays at or above the floor of 690 and the plan raises `CORE_TEST_FLOOR` in `tests/test_packaging.py` and the workflow to the measured count. (NFR-08, OQ-M5-12)
- [ ] G-02 zero ignored — the CI line `test "$ignored" -eq 0` stays satisfied: no `#[ignore]`, no `ignore` doctest. (NFR-08, OQ-M5-24)
- [ ] G-03 dependencies — `cargo tree -p stesura-core` contains no gtk, gio or glib; `Cargo.lock` has the same package list as main. (NFR-07)
- [ ] G-04 verification not weakened — a review diff check finds 0 removed `verify` calls on any write path and the ExternalChange test above passes. (NFR-10)
- [ ] G-05 module size — each source file of the core is at most 500 aggregate cyclomatic complexity, measured with the tool the plan names, or disclosed as not measured. (NFR-08)
- [ ] G-06 standard gates — `cargo test --locked -p stesura-core`, `cargo test --locked --workspace --all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` all pass; Italian and keyboard smokes are unchanged. (MC-01)

**Docs deliverable (worktree ../stesura-m3docs)**

- [ ] bible diff — `git diff main -- docs/canon/ui-design-bible.md` touches only 4.4, 6.4 and section 10; token table values unchanged (`page.pad-top` 70 px and pad-bottom 90 px, `type.chapter-head` "4 em above, 2 em below"); the set of token IDs before and after is equal. (FR-31, FR-32, EC-47, EC-48)
- [ ] bible content — 6.4 has an Empty chapter state naming head, `page.pad-top`, one empty line and pad-bottom; the drop-cap deferral is marked with the canon gap vocabulary and listed in section 10; the icon sentence about the drop cap S is byte-equal. (FR-31, FR-33, EC-47, EC-49)
- [ ] DEVELOPMENT.md diff — only an appended checkpoint dated 2026-12-22 (earlier checkpoints byte-equal) with the three decisions, source "owner decision", the Orca-tested-locally-for-the-spikes statement, IBus and AT-SPI readback not performed, UAT at 0 of 6, and no CI or UAT result claimed. (FR-34, FR-35)
- [ ] PR scope — `git diff --name-only main` lists exactly the two files; none under crates/, src/, tests/, .github/; the PR is a draft with base main (`gh pr view --json isDraft,baseRefName`); no flatpak dispatch and no merge. `application.yml` is path-filtered and does not run for these files: report it as not run, never as green. (FR-36, EC-50)

### 7.3 Acceptance tests

<!-- OWNER: sp-pm (initial draft), sp-qa (enrichment).
     Map each FR to at least one acceptance test.
     "Existing tests affected" lists tests that must break or be updated
     because the FR changes existing behaviour. Leave blank for net-new behaviour.

     UI-visible FRs: every FR that produces, modifies, or controls a user-visible
     surface (component, screen, state, motion, layout, copy that appears on
     screen) MUST have at least one acceptance test row whose Then clause asserts
     compliance with ${docs-root}/canon/ui-design-bible.md — e.g. "Then the empty
     state renders the EmptyState component in its `idle` variant per canon
     §components.EmptyState". Use canon vocabulary (component names, state IDs,
     token IDs) rather than generic prose. sp-qa enforces this in its
     UI-compliance coverage step. If the canon file is absent, sp-qa surfaces
     the canon-absent notice instead and tests fall back to feature-intrinsic
     assertions. -->

<!-- sp-qa enrichment note: rows appended after the PM rows (none removed or replaced); where a PM row disagrees with section 5.1 the appended row follows 5.1 (OQ-M5-25). -->

<!-- Section 7.3 note: the canon file docs/canon/ui-design-bible.md exists, so the canon-absent notice does not apply. FR-01 to FR-30 have no GTK surface (GTK-free core); the failure banner (parent FR-12) and the editor views are Milestone 6. UI-canon rows are the three bible FRs (FR-31 to FR-33), whose Then clauses cite canon vocabulary. -->

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | A session on the NFR-01 fixture with a store that counts file-system calls | a character is typed at a mid-book position | The edit is applied, the history and change report are updated, and the counted file-system calls are 0. | Session tests that assert a file changed right after an edit (synchronous persistence) are rewritten. |
| FR-01 | The same session | 50 edits are recorded in a row | Zero file-system calls occur before the first flush; an unflushed-edit count equals 50. |  |
| FR-02 | An empty session | 51 single-edit groups are recorded, each closed by a paragraph break | Undo steps back 50 groups and the 51st Undo reports nothing to undo; the oldest group is the one evicted. | Tests pinning HISTORY_LIMIT = 50 as an edit count are updated to count groups. |
| FR-02 | A session with 50 closed groups | one more group is closed | History length stays 50 and the most recent 50 groups are undoable in order (negative: no panic, no growth). |  |
| FR-03 | A session with a clock that never advances | the text "hello world" is typed character by character | Two groups exist: "hello " and "world"; one Undo removes "world" only. |  |
| FR-03 | An open typing group | a paste, then a deletion, then a paragraph break are applied in turn | Each of the three closes the group and forms its own action; Undo reverts them one at a time. Negative: a single character typed after a paste starts a new group. |  |
| FR-04 | An injected clock and an open typing group | the clock advances 999 ms, then a character is typed | The character joins the open group. |  |
| FR-04 | The same group | the clock advances 1000 ms, then a character is typed | A new group starts, and Undo removes only the last character. Negative: no wall-clock sleep is used. |  |
| FR-05 | An open typing group in chapter 2 | a structural command (split chapter) is executed | The group is closed before the command; Undo reverts the split first and then the typing separately. |  |
| FR-05 | An open typing group | the view-change call and then the close call are made | Each call closes the group and flushes it; after close the history is gone. Negative: a view change with no open group creates no empty history entry. |  |
| FR-06 | A typed edit in chapter 3 at scalar offset 12, then the caret moved elsewhere | Undo is called | The result gives the caret at chapter 3 offset 12 and the affected place as chapter 3 UUID with the reverted scalar range; Redo returns the caret after the replayed text. |  |
| FR-06 | An empty history | Undo is called | A typed "nothing to undo" outcome is returned with no place and no change. |  |
| FR-06 | A multi-chapter undo (merge) | Undo is called | The affected place names the restored chapter UUID and offset 0 in it, in scalar offsets with non-ASCII text in the chapter. |  |
| FR-07 | A chapter with text, and a composite action that edits text and then splits the chapter | the composite is applied and Undo is called once | Text and structure both return to the earlier state in one step; Redo reapplies both in one step. |  |
| FR-07 | A composite action built with zero steps | it is committed | It is rejected as empty and creates no history entry (negative). |  |
| FR-08 | A composite whose structural step is forced to fail by fault injection | the composite is applied | The manuscript, the history length and the chapter files are byte-equal to the state before; the error is typed. |  |
| FR-08 | A composite whose first text step fails validation (U+FFFC in the replacement) | it is applied | No step is applied and the history is unchanged. |  |
| FR-09 | Two views holding the same session handle | view A records an edit and view B calls Undo | B undoes A's edit; both receive the change report; there is a single history. |  |
| FR-09 | A session closed after edits | a new session is opened on the same book | The new history is empty and Undo returns nothing to undo; the text is the flushed text (negative: no history is restored from disk). |  |
| FR-10 | A one-chapter replacement of 3 scalars by 5 | the edit is applied | The report holds exactly one entry: that chapter UUID, the old range of 3 scalars and the new length 5; structure-changed is false. |  |
| FR-10 | A merge, a split and a cross-chapter delete | each is applied | The reports list every touched chapter, and structure-changed is true for merge and split only. Negative: an edit that changes nothing returns an empty report. |  |
| FR-11 | Two untitled chapters with text | Backspace is pressed at offset 0 of the second | The chapters merge, the text is joined, the caret sits at the old boundary, and one Undo restores both chapters with their UUIDs. |  |
| FR-11 | Delete is pressed at the end of the first of two untitled chapters | the key is applied | The result is identical to the Backspace case above. |  |
| FR-11 | The first chapter of the book | Backspace is pressed at its offset 0 | Nothing changes and a typed outcome says there is no previous chapter (negative). |  |
| FR-12 | Chapter 2 has a title | Backspace is pressed at its offset 0 | The manuscript and files are unchanged and the typed refusal "title would be lost" is returned; no history entry is created. |  |
| FR-12 | Chapter 1 is untitled and chapter 2 is titled | Delete is pressed at the end of chapter 1 | The refusal is returned because the following chapter is titled; nothing changes. |  |
| FR-13 | Three chapters with titles, selection from the middle of chapter 1 to the middle of chapter 3 | Delete is pressed | The selected text is gone, three chapters and their titles remain, and one Undo restores the text. |  |
| FR-13 | The same selection | a character is typed over it | The character replaces the selection, boundaries and titles are kept, and the chapter 2 body remains as an empty chapter if fully selected. |  |
| FR-13 | Every chapter is fully selected | Delete is pressed | All chapters remain, each empty, and the manuscript is not left without chapters (negative). |  |
| FR-14 | Selection that starts at the end of chapter 1 and ends at the start of chapter 2 | Delete is pressed | The edit removes no virtual newline: the text is unchanged or refused with a typed outcome, and both chapters remain. |  |
| FR-15 | Two chapters with section markers and shared anchors | they are merged | The result is either a merged chapter with both first-section markers kept or a typed error; no panic and no marker lost. |  |
| FR-15 | A merge where both bodies carry the same identifier | the merge is applied | A typed error is returned and the manuscript is unchanged (negative). |  |
| FR-16 | A fake clock and one unflushed edit | the clock advances 800 ms | One flush is started; at 799 ms none is. |  |
| FR-16 | Continuous edits every 200 ms for 6 s on the fake clock | the clock runs | A flush starts no later than 5 s after the first unflushed edit (periodic bound). |  |
| FR-17 | A store whose write blocks for a gate released by the test | a flush has started and 20 edits are recorded | All 20 calls return while the write is still blocked, and the thread that records is different from the worker thread. |  |
| FR-17 | The same blocked write | the gate is released | The worker completes and the flush state returns to clean (negative: no deadlock on close). |  |
| FR-18 | A flush blocked in progress and 10 further edits recorded | the gate is released | At most one more flush runs and its result equals the latest manuscript; intermediate states are never written. |  |
| FR-19 | A 100-chapter book, one edit in chapter 40 | a flush runs | Exactly one chapter file is rewritten; all other chapter files keep their modification identity. |  |
| FR-19 | No edit since the last flush | a flush is requested | No file is written (negative). |  |
| FR-20 | An unflushed edit | the flush-and-wait call is made | It returns only after the text is durable; a new session read from disk contains it. |  |
| FR-20 | A failing store | the flush-and-wait call is made | It returns the typed failure outcome and the prose is still in memory (negative). |  |
| FR-21 | A flush running on the worker | Undo is called | Undo waits for or queues behind the flush, the final disk state equals the post-Undo manuscript, and no data race or lock error occurs. |  |
| FR-21 | A flush running | a structural command is executed | The command runs after a flush barrier; the book stays consistent and the typing group was closed first. |  |
| FR-22 | Typed text in a chapter that creates a new section, flushed | Undo and then Redo are called | Redo and the next flush produce the same persisted bytes as before; no second identifier is assigned for the same section. |  |
| FR-23 | The test crate | the compile-time Send assertions are built | They compile for the session state, open book, manuscript and library handle. |  |
| FR-24 | A store failing every write | 20 edits are typed and a flush fails | The 20 edits are in memory, the history holds them, Undo works, and a further edit is accepted (negative: no sticky poisoned flag). | Tests that pin a session as unusable after a failure are rewritten. |
| FR-24 | A failure after the journal intent was staged | an edit is recorded | The edit is accepted and the flush state is failed with the typed outcome. |  |
| FR-25 | Fault injected before staging, after staging, in recovery, and on an unreadable manifest | each flush fails | The four outcomes are returned as four distinct typed values, never one generic error. |  |
| FR-26 | An external program changed chapter 2 on disk and the session holds new text for chapter 2 | a flush runs | The outcome is external change; the files are untouched; "keep my text" retains the unsaved prose in a separate retained location and leaves the external file as it is. |  |
| FR-26 | The same state | "reload and reapply" is chosen | The book reloads from disk, the session's own edits are reapplied where they do not overlap, and an overlap is reported as a typed conflict with no text dropped (negative). |  |
| FR-26 | The same state | the flush is retried without choosing | It fails again with the same outcome; the external change is never overwritten. |  |
| FR-27 | A fault after staging with a pending intent | the session handles the failure | The pending intent is replayed, the book is reloaded, the in-memory prose is retained, and the next flush succeeds. |  |
| FR-27 | The manifest is deleted on disk | a flush runs | Reopen-required is returned together with the retained prose (negative: only this case ends the session). |  |
| FR-28 | A store that fails once and then works | the first flush fails and the next debounce fires | The second flush succeeds with no reopen and the state returns to clean. |  |
| FR-29 | A session in each state | the state is read | It reads clean, dirty and failed(outcome) correctly; a view needs no extra call to learn the outcome. |  |
| FR-30 | The NFR-01 and NFR-02 fixtures generated from a fixed seed | the measurement is run | Latency percentiles (p50, p95, p99), flush cost, memory with and without history, the hardware and the commit are recorded in DEVELOPMENT.md; a run on another seed gives the same word and chapter counts. |  |
| FR-31 | The bible at main | the docs change is applied | Section 6.4 (and 4.4 if needed) states head, page.pad-top, one empty line and page.pad-bottom for an empty chapter, in canon token IDs (UI-canon row). |  |
| FR-32 | The bible at main | the docs change is applied | Top spacing reads page.pad-top and then type.chapter-head 4 em above, with no new token invented (UI-canon row); negative: the existing 2 em below value is unchanged. |  |
| FR-33 | The bible at main | the docs change is applied | The drop cap rule in 6.4 is marked deferred to the paginated widget and not drawn in the continuous editor, and the canon gap vocabulary is used for the deferral (UI-canon row). |  |
| FR-34 | DEVELOPMENT.md at main | the docs change is applied | A dated 2026-12-22 checkpoint lists the three decisions with the source "owner decision"; no earlier checkpoint is edited. |  |
| FR-35 | DEVELOPMENT.md at main | the docs change is applied | The checkpoint states Orca was tested locally by the owner for the spikes, that IBus and AT-SPI readback were not performed, and that UAT stays at 0 of 6 (negative: it does not claim Orca acceptance for production). |  |
| FR-36 | Branch docs/m3-canon-decisions from main in its own worktree | git diff --stat main is run | Exactly docs/canon/ui-design-bible.md and DEVELOPMENT.md changed, the PR is a draft, and no merge or flatpak.yml dispatch was made. |  |
| FR-14 | Chapter 1 with text, a replacement that contains a newline character typed in its middle | the edit is applied | A paragraph break is created inside chapter 1, the chapter count is unchanged, and no virtual newline is added or removed (negative). |  |
| FR-22 | Typed text that creates a section, then Undo before any flush | a flush runs | The persisted section state equals the Undo state, and no identifier remains assigned for the undone section (negative). |  |
| FR-23 | A stored type that holds an Rc is introduced in a test build | the Send assertions are compiled | Compilation fails, proving the assertion detects non-Send types (negative). |  |
| FR-25 | Two chapter files, with a fault injected after the first file is published and before the second | the flush fails | The outcome is partially published, distinct from nothing written, and it names the recovery needed. |  |
| FR-28 | A store that fails on every write | retries happen over 10 debounce intervals | At most one attempt is made per interval, the outcome stays the same, no panic occurs and the prose stays in memory (negative). |  |
| FR-30 | A fixture generator given wrong counts | the measurement starts | It refuses to record a result when the word or chapter counts differ from the fixture definition (negative). |  |
| FR-31 | The bible after the change | the pre-existing sections are compared with main | No token value, other component or section outside 6.4 and 4.4 changed; chapter-head 2 em below is unchanged (UI-canon row). |  |
| FR-32 | The bible after the change | the pad values are read | page.pad-top 70 px and page.pad-bottom 90 px are unchanged and no new token ID appears (UI-canon row). |  |
| FR-33 | The bible after the change | the section 10 open points and 6.4 anatomy are read | The anatomy still lists the drop cap for the paginated page and the deferral names the continuous editor only (UI-canon row; negative: the icon description of the drop cap S is untouched). |  |
| FR-34 | DEVELOPMENT.md after the change | the file is compared with main | Only an appended checkpoint exists and no UAT or CI result is claimed that was not observed (negative). |  |
| FR-35 | DEVELOPMENT.md after the change | the Orca statement is read | It says "tested locally by the owner for the spikes", does not say the production editor passed Orca, and IBus and AT-SPI readback are stated as not performed (negative). |  |
| FR-36 | The docs PR | its changed files are listed | No file under crates/, src/, tests/ or .github/ appears (negative); the base branch is main. |  |
| FR-01 | A session on the NFR-01 fixture and a replacement holding U+FFFC | the edit is submitted | A validation error is returned, no history entry exists, the open group is unchanged and the counted file-system calls are 0 (negative). |  |
| FR-05 | An open typing group | close_group is called twice, then flush_and_wait is called (the view-change sequence; section 5.1 has no separate view-change call and close_group does not flush) | One group is closed once, the second call creates no empty entry, and the typing is durable after flush_and_wait (aligns the second FR-05 row above with the API; see OQ-M5-25). |  |
| FR-06 | Undo then Redo of the same typed edit in chapter 3 | each is called | Undo returns caret and place (chapter 3 UUID, reverted scalar range) and Redo returns the caret after the replayed text; Ok(None) with no place is the "nothing to undo" outcome, as the API returns it (aligns the FR-06 empty-history row; OQ-M5-25). |  |
| FR-07 | A composite of two text steps and a structural step, then a storage failure on Undo | Undo is called | SessionError::Storage is returned, the cursor does not move and memory and history are as before (negative). |  |
| FR-07 | A composite with an empty step list | run_composite is called | Ok(None) is returned, no barrier flush is forced and no entry exists (the API result, EC-08; replaces "rejected as empty" in the earlier row; OQ-M5-25). |  |
| FR-08 | A composite whose compensation write-back also fails | the composite is applied | SessionError::Storage is returned, the manuscript is restored in memory, the session is Dirty and the next flush rewrites the restored text (EC-37, negative). |  |
| FR-10 | An Undo and a Redo of a cross-chapter edit | the returned reports are applied to a mirror of the manuscript | The mirror equals manuscript() after each step, with ranges in scalar offsets for non-ASCII text. |  |
| FR-11 | The first chapter of a book, and the last chapter of a book | Backspace at offset 0 of the first and Delete at the end of the last are pressed | Unchanged is returned with no key and no entry; this replaces the "typed outcome says there is no previous chapter" wording of the earlier row (EC-06, EC-07; OQ-M5-25). |  |
| FR-12 | Chapter 2 has a title | Backspace is pressed at its offset 0 and join_at_boundary is called | Refused(TitledChapter) is returned, no flush job is sent (no barrier), files, manuscript and history are unchanged (negative). |  |
| FR-12 | Chapter 1 has a title and chapter 2 is untitled | Delete is pressed at the end of chapter 1 | The chapters merge and chapter 1 keeps its title: the refusal applies to the absorbed chapter only (OQ-M5-07). |  |
| FR-14 | Chapters 1 and 2 with text | Delete is pressed on a range that is exactly the separator | EditOutcome::BoundaryKey is returned (the "refused with a typed outcome" of the earlier FR-14 row), the text is unchanged and the separator count stays chapters minus one. |  |
| FR-14 | Chapters 1 and 2 with text | a non-empty text is typed over exactly the separator | The text lands at the end of chapter 1 and the separator stays (EC-26, negative). |  |
| FR-15 | Chapter 2 opens with a marked section | join_at_boundary and execute(Merge) are called | Refused(MarkedSection) and no change; shared anchors give Rejected(DuplicateIdentifier); in neither case a panic or a lost mark. The architecture chooses refusal, not a lossless merge (EC-23). |  |
| FR-16 | One edit at t0 and a second edit at t0 plus 700 ms | the clock is advanced to t0 plus 1499 ms and then 1500 ms | No flush at 1499 ms and one flush at 1500 ms; a continuous edit run starts a flush at 5000 ms after the first edit (boundary inclusive, OQ-M5-32). |  |
| FR-18 | A flush that is blocked and fails after release, with 10 edits recorded during it | the gate is released | Only one retry is scheduled, 800 ms later, with the latest snapshot (negative: no queue of stale snapshots). |  |
| FR-21 | A flush held by the gate | Undo of a text group is called | Undo completes in memory without waiting, the state stays Dirty and the next flush writes the undone text (the architecture, EC-42; the earlier row says waits or queues; OQ-M5-25). |  |
| FR-23 | The production build | cargo test --locked -p stesura-core runs the doctests | The compile_fail doctest using Rc fails to compile and is counted as passed; no ignore attribute is used, so the CI count of ignored tests stays 0 (aligns the earlier FR-23 negative row; OQ-M5-24). |  |
| FR-25 | Each of the five failure kinds, once with an edit made during the flush | the flush fails | The state is Failed with the matching variant and recovered flag, and every typed word is in memory or on disk (NFR-04). |  |
| FR-26 | "Keep my text" chosen while a different file already sits at the retained path | the choice is applied | ExternalChange is returned, nothing is overwritten, prose and history are unchanged and the author can choose again (EC-38, negative). |  |
| FR-26 | A session in Clean or Dirty state | reconcile is called | Ok(None) is returned and nothing is touched (negative). |  |
| FR-27 | A pending intent left by another process | a flush runs | The RecoveryRequired path replays it, the book reloads, the prose is kept and the next flush succeeds (EC-35). The "Reopen-required" of the earlier row is Failed(Unrecoverable) with requires_reopen() true (OQ-M5-25). |  |
| FR-29 | A session going Dirty, flushing and failing with an external change, then reconciled | flush_state is read after each step | It reads Dirty, Dirty while the job runs, Failed(ExternalChange) and then Dirty or Clean as the choice dictates, with no other call needed. |  |
| FR-29 | A session after Unrecoverable and a restored manifest | retry_recovery succeeds | The state becomes Dirty and then Clean after the next flush; requires_reopen() is false again (negative: it was true only during Unrecoverable). |  |
| FR-30 | A measurement run on a debug-profile build | the thresholds are evaluated | Recorded numbers state the profile; the gating assertion applies only to the release profile with STESURA_MEASURE=1, and CI runs the correctness assertions only (OQ-M5-24). |  |
| FR-33 | The bible after the change | the drop cap anatomy line of 6.4 and the section 10 list are read | The deferral names "continuous editor" and "paginated widget", is marked with the canon gap vocabulary and is listed in section 10 (UI-canon row, EC-49). |  |

**sp-qa enrichment: verification approach for each NFR with a metric** (the rows above map FRs; these rows map the metrics of section 3)

| NFR | How it is verified | Where |
|-----|--------------------|-------|
| NFR-01 | Recording latency percentiles on the NFR-01 fixture plus a per-thread storage counter that must read 0 on the recording path; threshold applied in release measure mode, counter asserted always. | 7.2 Measurement, 7.1 storage counter |
| NFR-02 | Same fixture with a gated flush holding an injected 500 ms write; p95 below 10 ms in measure mode; the "returns while the gate is closed" assertion runs always. | 7.2 Measurement, flush tests |
| NFR-03 | Resident-set delta with one test thread against an empty history, ceiling 64 MiB provisional; deterministic companion that counts chapter allocations held only by history. | 7.2 Measurement, 7.1 History |
| NFR-04 | Fault matrix over every write index of a two-chapter flush, with and without an edit during the flush; 100 percent must end with all typed text present. | 7.2 Failure handling |
| NFR-05 | Injected-clock tests at 4999 and 5000 ms on continuous typing. | 7.1 FlushSchedule, 7.2 Debounce |
| NFR-06 | Exactly one chapter file rewritten for one edit on the 100-chapter fixture; unchanged inode and modification time of the others. | 7.1 storage additions, 7.2 |
| NFR-07 | cargo tree and Cargo.lock comparison with main (gate G-03). | 7.2 Contract gates |
| NFR-08 | Tests in their own file, test list count not lower, ignored count 0, complexity per file measured or disclosed (gates G-01, G-02, G-05). | 7.2 Contract gates |
| NFR-09 | Static check that no clock read exists outside clock.rs and that no test sleeps (search for sleep and Instant::now in the test files). | 7.1 clock.rs |
| NFR-10 | External-change test of flush_manuscript plus a review check of 0 removed verify calls (gate G-04). | 7.1 storage additions, 7.2 |

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

- [ ] **OQ-M5-01** — [ASSUMED] OQ-01, OQ-02 and OQ-03 of the parent spec are adopted exactly as written (instruction of the owner); this spec decomposes them into FR-03, FR-04, FR-05, FR-11 to FR-14.
- [ ] **OQ-M5-02** — [ASSUMED] The history limit of 50 counts grouped actions, not edits (FR-13 asks for at least 50 grouped actions; the private limit today counts edits).
- [ ] **OQ-M5-03** — [ASSUMED] Debounce is 800 ms after the last edit (the value of today's autosave), with a maximum of 5 s from the first unflushed edit during continuous typing; the parent states only "debounced" and "periodic flush".
- [ ] **OQ-M5-04** — [ASSUMED] The typing pause that closes a group is 1 s (OQ-03 says "about 1 s"); the boundary is inclusive at 1000 ms.
- [ ] **OQ-M5-05** — [ASSUMED] "Affected place" is the chapter UUID plus a Unicode scalar range inside it; the caret is a (chapter UUID, scalar offset) position, as in the change report.
- [ ] **OQ-M5-06** — [ASSUMED] An edit that changes nothing, and a refused boundary key, create no history entry; the refusal is a typed outcome.
- [ ] **OQ-M5-07** — [ASSUMED] Where a Delete at the end of the previous chapter reaches an untitled next chapter, it merges the same way as Backspace at the start of that chapter; the refusal for a titled chapter applies to the chapter that would be absorbed.
- [ ] **OQ-M5-08** — [ASSUMED] "Keep my text" retains the unsaved prose through a new typed entry point of the journal module into a retained location that never overwrites the externally changed files; the location and file format are decided by sp-architect and need no change to the Milestone 4 format.
- [ ] **OQ-M5-09** — [ASSUMED] "Reload and reapply" reapplies the session's edits only where they do not overlap external changes; an overlap is a typed conflict that keeps both texts.
- [ ] **OQ-M5-10** — [ASSUMED] The memory ceiling of NFR-03 (64 MiB for 50 groups on the large fixture) is provisional; the parent says budgets are fixed from the first measurements. The 500-card part of the NFR-02 fixture does not exist in the core and is out of the measurement; the fixture generator is deterministic (fixed seed) and I did not locate existing fixtures in the repository.
- [ ] **OQ-M5-11** — [ASSUMED] The reference hardware for MC-03 is the owner's machine (parent OQ-05); results from CI runners may be recorded as additional, non-gating evidence.
- [ ] **OQ-M5-12** — [ASSUMED] The new tests rewrite the tests that pin synchronous persistence, the sticky poisoned flag and the silent boundary no-op; the counted core test floor does not drop.
- [ ] **OQ-M5-13** — [ASSUMED] An Undo that leaves an orphan section file (MR-12) stays documented and is not fixed here.
- [ ] **OQ-M5-14** — [ASSUMED] Another `Library` handle changing the book is detected by the existing baseline verification at flush time (external change), not by watching files.
- [ ] **OQ-M5-15** — [ASSUMED] Wording of the M3 decisions: "top spacing: pad-top then 4 em" means the 4 em above the chapter head (`type.chapter-head`) is added after `page.pad-top`, and the bible's current "4 em above" value is kept; the drop cap is recorded as a canon gap deferred to the paginated widget, not removed from the anatomy of section 6.4.
- [ ] **OQ-M5-16** — [ASSUMED] The Orca statement is recorded as "tested locally by the owner for the spikes" with no date and no result details beyond what the owner said; IBus and AT-SPI readback remain "not performed", and UAT stays 0 of 6.
- [ ] **OQ-M5-17** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] The persistent failure banner and the working save path in the UI (parent FR-12, bible 6.8, Milestone 6). This milestone only exposes the state (FR-29).
- [ ] **OQ-M5-18** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Native `GtkTextView` undo disabled, the input-path smokes (R-01 at the GTK level) and NFR-01 on the release profile (Milestone 6).
- [ ] **OQ-M5-19** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Titled-chapter merge that keeps the title in Darlings (Milestone 7).
- [ ] **OQ-M5-20** — Vision alignment: no conflict with the non-goals. The spec serves P1 (caret and place on Undo), P2 (no word lost silently), P5 (no focus-stealing; the banner is Milestone 6) and bet B1 (GTK-free core). Section 7.3 has no UI-canon rows for FR-01 to FR-30, because they have no surface.
- [ ] **OQ-M5-21** — Assessment: see `docs/specs/sp-20261223-m5-editing-session-m3-canon-decisions-assessment/consolidated-inputs.md` and its three reports. Its caveats stay open for sp-architect: `Send` status unverified (FR-23), the fixtures of NFR-01 and NFR-02 not located, the 1,690-line file split (NFR-08), thread-local fault seams (an architect task so the fault matrix covers the worker), and the full-book verification cost per flush (NFR-10 forbids weakening it without owner approval).
- [ ] **OQ-M5-22** — The owner authorized pushing both branches and opening draft PRs; merging and `flatpak.yml` are not authorized, and the worktree `../stesura-m3docs` does not exist yet.

- [ ] **OQ-M5-23** — [ASSUMED, sp-qa] The word-ending scalar of M5D-05 is any Unicode whitespace (including U+00A0 and U+3000), not punctuation; Backspace followed by Delete at the same caret, and a deletion of a multi-scalar range, are not part of a single-deletion run. M5D-05 says "whitespace scalar" and "consecutive single deletions" without defining either; tests in 7.1 grouping.rs follow this reading. Sp-architect to confirm or correct.
- [ ] **OQ-M5-24** — [TESTABILITY-BLOCKING, sp-qa] M5D-16 puts latency, flush and memory measurements in `#[ignore]` tests, but `.github/workflows/application.yml` ("Core tests (counted)") fails the build unless the count of ignored tests is 0, and `compile_fail` doctests count as passed while an `ignore` doctest would not. Proposed resolution used in 7.2: ordinary tests whose correctness assertions (counts, zero storage calls, allocation bound) always run, with timing and memory thresholds applied only when `STESURA_MEASURE=1` on a release build with one test thread; no wall-clock assertion runs in CI (NFR-09, flaky). Needs sp-architect or owner decision before the plan; the alternative (a separate non-counted CI step or an ignored-test exemption) changes CI.
- [ ] **OQ-M5-25** — sp-qa found acceptance rows written by sp-pm that disagree with the contract of section 5.1; they are kept (not deleted) and the new rows of 7.3 follow 5.1 and section 6.1, the tests in 7.1 and 7.2 follow 5.1. Differences: FR-05 "view-change call" (no such call; `close_group` plus `flush_and_wait`, and `close_group` does not flush); FR-06 "typed nothing-to-undo outcome" (`Ok(None)`); FR-07 empty composite "rejected as empty" (`Ok(None)`, EC-08); FR-11 "no previous chapter" outcome (`Unchanged`, EC-06/07); FR-21 "Undo waits for or queues" (in memory, no wait, EC-42); FR-23 negative "Rc stored type in a test build" (a `compile_fail` doctest); FR-26 "overlap" (per chapter, M5D-09); FR-27 "Reopen-required" (`Failed(Unrecoverable)`). Sp-pm to reconcile the earlier rows if it wants them reworded; sections 2 and 5 are not changed here.
- [ ] **OQ-M5-26** — [ASSUMED, sp-qa] After `reconcile(KeepMine)` the book is reloaded from disk and history is cleared, so `manuscript()` shows the disk text and the session text lives only in the retained copy. Section 5.1 says the book reloads but not what `manuscript()` shows; tests assert the disk text with the retained copy readable. Confirm with sp-architect, because the alternative (the session keeps showing its own text and stays Dirty) would re-trigger ExternalChange at the next flush.
- [ ] **OQ-M5-27** — Behaviour is unspecified when an external writer adds a chapter, or changes order or titles in `book.toml`, while the session is dirty (text saves reject a changed chapter set with `InvalidStructuralEdit`, the classification table has no row for it). Tests accept `ExternalChange` or `Unrecoverable`, require no panic and no lost prose; the exact outcome needs an architect decision.
- [ ] **OQ-M5-28** — FR-09 and FR-10 say a change report reaches "every view", but section 5.1 has no event or subscription API: the report is returned to the caller of each call and the host must forward it. Tests check the return values and the single shared history only. Milestone 6 must define the forwarding.
- [ ] **OQ-M5-29** — Unspecified in OQ-02 and 5.1: (a) what happens to a section whose heading lies wholly inside a cross-chapter selection that is deleted; (b) which refusal wins when the absorbed chapter is both titled and opens with a marked section. Tests require a typed, deterministic, non-panicking result and pin whichever the architect names.
- [ ] **OQ-M5-30** — Canon vocabulary note for FR-31 to FR-33: the bible's token table writes the bottom padding as the combined row `page.pad-top` / `pad-bottom`, so the literal string `page.pad-bottom` does not occur (it appears in FR-31 and FR-32 text). Tests for the docs branch compare the token-ID set before and after and accept the combined row; they do not require the literal string. Also, §6.4 and the token table already say "4 em above" for `type.chapter-head`; the 2026-12-22 decision therefore adds the pad-top-then-4-em order and the empty-chapter state, and the "unchanged value" assertions guard against editing the 4 em and 2 em values. No CANON GAP comment was filed because the canon file and anchors 4.4, 6.4 and 10 exist.
- [ ] **OQ-M5-31** — Whether `StorageFailure` and `SessionError` implement `Display` is not stated in 5.1. If they do, the unit test of 7.1 requires no path or prose in the text (security-baseline error exposure); if not, the check applies to the mapping that Milestone 6 adds to `src/ui/error_text.rs`.
- [ ] **OQ-M5-32** — [ASSUMED, sp-qa] "At most 5 s after the first unflushed edit" is inclusive: the flush is due at exactly 5000 ms, and the unflushed window is at most 5000 ms (NFR-05).
- [ ] **OQ-M5-33** — [ASSUMED, sp-qa] The counted core test floor in `.github/workflows/application.yml` and `CORE_TEST_FLOOR = 690` in `tests/test_packaging.py` should be raised to the measured count in the same pull request (raising only strengthens the gate). The session tests moved to `editing_session/tests/` keep the 38 originals, rewritten ones are listed by name in the plan, and no test is deleted. Dependency on sp-plan: a pure-move commit first, then the rewrites.
- [ ] **OQ-M5-34** — Regression coverage added for latent issues of the assessment: `Body::merged` panic and dropped first-section marker, the silent boundary no-op, the sticky poisoned flag, thread-local fault seams, `Library` clone detection, and the unverified `Send` status. The Rc inside `document/edit.rs` flattening (M5D-14) is the one place the Send assertion may fail first; if it does, the Rc to Arc change is part of the same task and needs no new test beyond the assertion.

---

## 9. Glossary

**Conditional** — omit this section if `parent_spec` is set and its §9 covers every domain term used in this spec.

<!-- If a parent_spec exists, inherit its glossary (spec §9).
     Only add terms here that are new to THIS spec or that refine
     a parent definition for this specific context.
     Do not redefine terms from the parent — reference them. -->


| Term | Definition |
|------|------------|
| | |
