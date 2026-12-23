The report below is the full text for `storage-journal-review.md`. I did not write it to disk. My role has no file-write grant, and my brief says to return findings directly, so the caller needs to save it. This is a static review at 54d21d3. I ran no tests or builds.

# Storage and journal review for M5 (editing session)

Scope: `storage.rs`, `storage/`, `storage/journal/` under `/home/stesura-dev/stesura-m5/crates/stesura-core/src`.
Size: about 16.8k lines, including about 7k lines of tests, and 695 `#[test]` functions in the core crate.

## Summary

The storage layer is mature and fits an in-memory session well. Every mutation is journaled with roll-forward replay. Baseline verification catches external changes, and writes are atomic, fsynced and locked per book. The M5 design hazards are all about synchronous I/O and ownership, and none is a defect today:

- Persistence is synchronous and takes `&mut OpenedBook`.
- A baseline check is repeated on every save.
- A write failure is terminal for the session.
- Nothing connects a failed flush to retained in-memory prose, and nothing checks `Send`.

## 1. Existing architecture and patterns

**Library handle.** `Library` is `Clone` and holds only two `PathBuf`s, with no lock and no cache (`storage.rs:149-159`). Each operation takes the per-book lock itself. It is cheap to move into a worker thread.

**Per-book lock.** `lock_book` (`journal/lock.rs:18`) opens `<book>/.write-lock` and calls the blocking `File::lock()`.
- It is an advisory flock.
- It excludes other processes and other `Library` handles, because each call opens a new file description.
- There is no try-lock and no timeout.

**OpenedBook.** It is the caller's baseline. Its fields are `manifest`, `document`, `baseline` (the exact text of every file and the name set of every folder), `report` and `reassignments`. Every mutator takes `&mut OpenedBook` and refreshes it only after the journal record is cleared (`apply_intent`, `journal.rs:405`). After an error it therefore still describes the disk it was loaded from.

**Persistence entry points.**
- Batch text save: `save_manuscript` (`journal/text_save.rs:74`) and `restore_manuscript` (`text_save.rs:90`, for Undo and Redo).
  - `restore_manuscript` does not assign section ids.
  - It diffs the manuscript against the book by `Arc::ptr_eq`, so unchanged chapters are not even serialized.
  - It writes only files whose bytes differ, and a net no-op stages nothing.
- Structural commands are `StructuralCommand::{apply, revert}` (`structural_command.rs`) over Metadata, Delete, Split and Merge. Each is built from `prepare(&OpenedBook, ..)`.

**The write path.** `apply_intent` runs these steps, all under one lock acquisition:
1. Take the lock.
2. Check no intent is pending.
3. Run `baseline.verify` (re-reads every recorded file and folder).
4. Validate the intent.
5. Stage `.pending-save.toml`, with an fsync of the file and of the directory.
6. Replay the writes (temp file, rename, fsync of the parent), with the manifest last.
7. Clear the record.
8. Record the new baseline.

**Intent size.** An intent holds both the old and the new Markdown text of each written file, not a delta.

**Recovery.**
- `recover_pending(id)` (`journal.rs:476`) takes the lock, replays or keeps both versions (`KeptBoth`) and clears the record. The caller must reload afterwards.
- `load` refuses with `RecoveryRequired` while an intent is pending.

**Error taxonomy.** The relevant errors are `ExternalChange`, `RecoveryRequired`, `CorruptJournal` and `ReopenRequired`. `Error::ReopenRequired` exists only so the session can report itself as poisoned.

**Test seams.**
- Fault injection (`journal/fault.rs`, `library_state.rs`) is `thread_local!` and test-only.
- `CHAPTER_READS` is also thread-local.

## 2. Findings that matter to M5

### Critical for M5 (design blockers, not current bugs)

**C1. The session persists synchronously, in the caller's thread, under the lock.**
- `EditingSession::persist_text` (`editing_session.rs:182-200`) calls `save_manuscript`. `undo`, `redo` and `execute` call `restore_manuscript` or `StructuralCommand::apply` inline.
- A call blocks on `File::lock()` and on several fsyncs (the staged record, each file, the parent directories, the record removal). The worst case is unbounded.
- FR-11 and MC-02 need the recording path to be memory only. See Spec Inputs, "Flush design".

**C2. A storage failure is terminal (`failed = true`, then `ReopenRequired` forever).**
- Examples are `editing_session.rs:194, 216, 236, 252`, and `inspect_err(|_| self.failed = true)` is used for every storage error.
- That includes `ExternalChange`, which is raised before anything is staged, so the disk is untouched and nothing was published.
- The session then discards the in-memory prose that never reached disk. MC-02 requires the opposite.
- Storage does not distinguish "nothing written" from "partially published" in its return type.
  - `apply_intent` documents it only in prose: "After an error past staging, run recover_pending."
  - The pre-staging errors are `ExternalChange` from `verify`, `RecoveryRequired`, and validation failures.
  - The post-staging errors are I/O errors from stage, replay or clear, and `ExternalChange` after `KeptBoth`.
  - Suggested fix: a small typed classification such as `Error::is_pre_publication()` or a `FailureStage` enum. Return it from the same module that owns `apply_intent`, so the session does not parse docs.
- Implication: `ExternalChange` is the likeliest real-world failure (sync tools, an external edit). It is the case where the session could safely keep the prose and offer reconcile.

**C3. There is no rebase or reconcile API.**
- After `ExternalChange` the only primitives are `Library::load` (a fresh `OpenedBook`) and `recover_pending` (finish a pending intent). Neither carries the session's unsaved `Manuscript` over.
- M5 needs a reopen path that does this:
  1. `recover_pending` if an intent is pending.
  2. `load` a fresh book.
  3. Offer the user keep-mine or keep-theirs, with "mine" retained.
- `retained.rs` already keeps intended bytes beside the book (`KeptBoth`, `RetainedCopy`), but only for post-staging divergence. A "keep my unsaved prose" copy for an unstaged conflict is not exposed.
- Suggested minimal API: add `Library::retain_unsaved(&self, id, &Manuscript) -> Result<RetainedCopy>`, built on `retained::retain`, or reuse `restore_manuscript` against a freshly loaded book once the user chooses.

### Important

**I1. Every save re-reads the whole book for conflict detection.**
- `Baseline::verify` (`baseline.rs:97`) reads and compares every recorded file (all chapters, notes, Darlings, sections, the manifest) and every folder listing, under the lock, on every flush.
- Cost is O(book size) of I/O per flush. At the NFR-01/02 fixture sizes this is likely the dominant flush cost, not the one-chapter write.
- The MC-03 latency and memory measurement must run with the flush included.
- Do not weaken the check (AGENTS.md section 2.5). If it is too slow, any optimization needs an ADR. Possible options are a stat-based pre-check or limiting verification to the files being written plus the manifest. Both change the conflict contract (FR-19, FR-20), so they need the owner's approval.

**I2. Whether `OpenedBook` and `Manuscript` are `Send` is unverified.**
- Nothing in the crate asserts `Send` or `Sync` (no `assert_send` found).
- `document/edit.rs:47` uses `Rc<SpanAttributes>` in a `Wrapper`. It looks local to the edit's flattening step, but I did not confirm it never lives inside `ChapterDocument`.
- Chapters are held as `Arc<ChapterDocument>` (`manuscript.rs:84`, `document/book.rs:67`), so a snapshot is cheap to share.
- Suggested fix: add `const _: fn() = || { fn is_send<T: Send>() {} is_send::<OpenedBook>(); is_send::<Manuscript>(); is_send::<Library>(); };` near `EditingSession`. This turns a late surprise into a compile error. If `Rc` leaks into stored model types, M5 must replace it with `Arc`. That is a one-line change, but it touches the document module.

**I3. Fault injection and the read counter are thread-local, so off-thread flush cannot be fault-tested with the current seam.**
- `fault::fail_at` (`fault.rs:39-55`) and `PLAN`, `ARMED` (`library_state.rs:178`) arm only the calling thread.
- A flush on a worker thread would never hit an armed fault. The `fault_matrix.rs` approach does not carry over.
- Suggested fix: make the plan per-`Library` (an `Arc<AtomicUsize>` field, compiled under `#[cfg(test)]`), or add a `flush` that runs synchronously on the test thread behind the same seam.
- This tension is already visible: `storage.rs:143` is `#[cfg(test)]` thread-local state inside production code.

**I4. A structural command is built from disk state and ignores unflushed prose.**
- `ChapterSplit::prepare`, `ChapterMerge::prepare` and `ChapterDeletion::prepare` take `&OpenedBook`, whose `document` and `baseline` are the on-disk state.
- If debounced text is pending, a structural command built from the book would split or merge stale prose. Its baseline check would also fail or silently drop the edit.
- OQ-03 says to close the group before a structural command, which implies a flush barrier. The session must flush (or write in memory a combined text+structure intent) before `execute`.
- Composite text+structure actions are not supported by any storage entry point.
  - `save_manuscript` handles text only (it rejects changes to chapter ids or their order).
  - Commands handle structure only.
  - A composite action must therefore be two sequential intents (text, then structure). Revert order must be the reverse.
  - A crash between the two leaves one half persisted. This is acceptable only if documented and recoverable.

**I5. The history entry is recorded before the persisted form is known.**
- `persist_text` records `after: persisted`, the manuscript re-read from the book after the save. Save may assign section ids (MR-08, EC-29), so Redo must restore those exact bytes.
- With an off-thread flush the entry exists before the flush finishes. The session must patch the recorded `after` (and the reassignments) when the flush result arrives.
- The doc comment on `persist_text` explains why this matters. Preserve it.

### Suggestions

**S1. Duplicate `#[cfg(test)]`.** `storage.rs` has `#[cfg(test)]` twice before `mod tests;` (near the end of the file). It is harmless, so remove one.

**S2. Two near-identical builders.** `split_chapter_as` (`journal.rs:96-134`) and `merge_chapters` (`journal.rs:146-185`) assemble `ManifestSource` and `ChapterSource` by the same shape.
- That is two copies, not three. Per AGENTS.md section 2.3 do not extract a helper (it would hide `?` early returns). Leave it unless a third caller appears.

**S3. `ChapterMetadataChange::apply` and `revert`** go through `Library::apply_metadata_change`, with different guards from the other three commands. Check that all four commands behave the same on `ExternalChange` before the session classifies errors uniformly.

## 3. Integration points the feature will connect to

| Need | Existing API | Gap |
|---|---|---|
| Debounced flush (FR-11) | `save_manuscript(&mut OpenedBook, &Manuscript)` | Takes `&mut OpenedBook`, so the worker must own the book or the session must lend it. See Flush design. |
| Undo and Redo of text | `restore_manuscript` (`pub(crate)`) | Inline and blocking. |
| Structure | `StructuralCommand::apply` and `revert` (`pub(crate)`) | Built from disk state. Needs a flush barrier. |
| Failure recovery | `recover_pending(id)`, `has_pending_save(id)`, `load` | No rebase API. No "keep unsaved prose" API. |
| Change report for views | `OpenedBook::section_reassignments()`, `load_report()` | Nothing reports which chapters changed. `changed_chapters` is private to the manuscript. |
| Pending-intent check at reopen | `has_pending_save` (pub) | `EditingSession::open` just fails with `RecoveryRequired`. |

## 4. Tech debt to resolve first

**Block or complicate M5:**
- `editing_session.rs` is 1690 lines, about 300 production and about 1390 test. The file-complexity limit (500) is likely fine for the production half. Splitting is advisable for `tests` into `editing_session/tests.rs` and for new modules: flush worker, history, change report (AGENTS.md section 2.2, "a new job gets a new module").
- Do not grow `journal.rs` (514 lines) or `text_save.rs` (1259 lines, 23 tests). A "keep unsaved prose" API belongs in `retained.rs`, not text_save.
- `storage/journal/text_save.rs` at 1259 lines may be near the aggregate cyclomatic limit once tests are excluded. Measure before adding to it, because the repo says to disclose unmeasured complexity.

**Existing smells (do not propagate):**
- `inspect_err(|_| self.failed = true)` repeated five times in the session is the C2 poison pattern.
- `#[cfg(test)]` thread-local counters inside production modules.

## 5. Test coverage baseline

- Storage is heavily tested. About 330 tests sit in `storage/**`, about half of them in the journal subtree.
  - `journal/fault_matrix.rs` (909 lines, 8 tests) injects a failure at each reach point and checks recovery.
  - There are acceptance tests for the ordered-chapter scenarios and for item files.
  - A lock test confirms that a second handle blocks until the guard is dropped (`lock.rs`, 300 ms negative check).
- Gaps relevant to M5:
  - No test of two writers in one process racing on the same book. The lock test uses a second `Library` on a thread, not a flush concurrent with an Undo.
  - No test that a save which fails with `ExternalChange` leaves `OpenedBook` usable and re-savable after `load`.
  - No test that `restore_manuscript` and `save_manuscript` are `Send`, or that a manuscript saved from a worker thread yields the same bytes.
  - No measurement of `apply_intent` cost versus book size (I1). There is no benchmark or fixture-scale test in `storage/`.
  - `ExternalChange` raised after `KeptBoth` (post-staging) versus before staging is not asserted as a distinct, classifiable outcome.
  - No test for a failure partway through a composite text+structure pair.

## What was done well

- The journal contract is precise: intents hold old and new text, replay is idempotent, a diverged destination is never overwritten, and the intended bytes are retained.
- `OpenedBook` refreshes only after the record is cleared, so an error leaves a consistent baseline. This is exactly what lets a session survive a failed flush if it is allowed to.
- The `Arc::ptr_eq` diff in `changed_chapters` makes a flush proportional to what changed. Equal content in a new allocation is still caught.

**Verdict:** this is a pre-implementation assessment, so there is no merge verdict. Treat C1 to C3 as design requirements for M5. I1 and I3 are the highest risks to MC-03 and MC-02 testing.

## Spec Inputs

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