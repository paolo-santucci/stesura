> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] M5 editing session ready for views, with the M3 canon decisions

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 5
```

**Date**: 2026-12-23
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-23
**Spec ref**: `docs/specs/sp-20261223-m5-editing-session-m3-canon-decisions-spec.md`

---

## 1. Context

This plan implements Milestone 5 of the long-plan (GTK-free editing session ready for views): history separated from persistence with at least 50 grouped actions, caret and affected place on Undo and Redo, composite text and structure actions and a change report (FR-01 to FR-10), the chapter-boundary rules OQ-01 and OQ-02 adopted as written (FR-11 to FR-15), a debounced, off-thread, changed-files-only flush with a flush-and-wait barrier (FR-16 to FR-23), failure handling that never poisons the session (FR-24 to FR-29), and the MC-03 measurement (FR-30); it answers R-01, R-02, R-03 and R-12. It also carries one separate docs-only deliverable, the three M3 canon decisions of 2026-12-22 (FR-31 to FR-36). The two deliverables are independent: **code** work runs in the worktree `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`, base main 54d21d3), **docs** work runs in `/home/stesura-dev/stesura-m3docs` (branch `docs/m3-canon-decisions` from main, created by TASK-01). Every task states its worktree; file scopes of tasks in one wave never overlap. Push and draft pull requests for both branches are owner-authorized (TASK-28, TASK-29); merging, marking ready and dispatching `flatpak.yml` are not. No task touches a file matched by the `ui-design-canon` UI-touch predicate (the GTK change is three mechanical call sites in a smoke `.rs` file; the bible is the canon itself), so the UI-compliance bullet does not apply and no canon-absent notice is needed (the canon file exists).

Ordering follows the code assessment (consolidated-inputs.md): the pure-move split of the 1,690-line `editing_session.rs` (TASK-02), the `Send` probe (TASK-03) and the docs worktree (TASK-01) are Wave 1. `Body::merged` becoming a `Result` (TASK-04) is Wave 2: it needs the `document/edit.rs` file that TASK-03 may have to touch for the `Rc` to `Arc` fix, and it delays nothing on the critical path (TASK-02, TASK-05, TASK-14, TASK-18, TASK-21, TASK-23, TASK-24). The session facade is rewritten once (TASK-21); capability code lives in the submodule that owns it so that TASK-22 (structural) and TASK-23 (flush) run in parallel on disjoint files. All code tasks of one wave share a single worktree and Cargo target, so each builder runs only its own module's tests during the task (for example `cargo test --locked -p stesura-core editing_session::grouping`) and the full suite is the wave gate.

**⚠️ Spec gaps (flagged, not invented; assumptions marked [ASSUMED] and logged in section 6)**
- OQ-M5-24 (testability-blocking): M5D-16 asks for `#[ignore]` release tests, but the counted CI step requires ignored == 0. This plan adopts sp-qa's proposal: ordinary tests whose correctness assertions always run, thresholds only with `STESURA_MEASURE=1` (TASK-25). Needs owner or architect confirmation.
- OQ-M5-25 (earlier PM acceptance rows differ from section 5.1): the plan follows section 5.1 and section 6.1.
- OQ-M5-26 (after KeepMine the book reloads and `manuscript()` shows disk text), OQ-M5-27 (external chapter-set or order change while dirty: tests accept ExternalChange or Unrecoverable, no panic, no lost prose), OQ-M5-29 (section heading inside a cross-chapter deletion; titled and marked together: TitledChapter wins), OQ-M5-31 (Display of StorageFailure without paths) are assumed as stated in the owning tasks.
- OQ-M5-28: change reports reach views only as return values; forwarding is Milestone 6.
- FR-09 and FR-10 mention "every view": satisfied by one shared session and returned reports (no subscription API).
- No FR is already satisfied without code. The spec has no section 6.3 Help Impact, so no help-update wave is generated.

---

## 2. Dependency Graph

```mermaid
graph TD
    T01["TASK-01 Create the docs worktree and record the three M3 canon decisions in..."]
    T02["TASK-02 Pure-move split of the editing_session tests and module skeleton fo..."]
    T03["TASK-03 Send assertions for the types the flush worker will move (early probe)"]
    T04["TASK-04 Body::merged returns a Result: no panic on shared identifiers, no d..."]
    T05["TASK-05 Manuscript::replace returns ReplaceOutcome; separator_only and repl..."]
    T06["TASK-06 Clock trait, SystemClock and the pure FlushSchedule"]
    T07["TASK-07 Pure grouping rule for typing, deletion and paste groups"]
    T08["TASK-08 Library::flush_manuscript with per-chapter section identity"]
    T09["TASK-09 Library::pending_progress: read-only classification of a pending in..."]
    T10["TASK-10 Library::retain_unsaved: keep unsaved prose in the conflicts area"]
    T11["TASK-11 Test-only per-thread counter of storage entry points"]
    T12["TASK-12 Seeded book fixture generator for the NFR-01 and NFR-02 sizes"]
    T13["TASK-13 Record the 2026-12-22 canon checkpoint and the Orca statement in DE..."]
    T14["TASK-14 ChangeReport, Place and HistoryStep, with inversion for Undo"]
    T15["TASK-15 Chapter-boundary decision (OQ-01, OQ-02): BoundaryKey and typed ref..."]
    T16["TASK-16 StorageFailure, FlushState, SessionError and the classification of ..."]
    T17["TASK-17 StructuralRequest, command preparation and composite execution with..."]
    T18["TASK-18 History: grouped entries, 50-group limit, cursor and identity fold-..."]
    T19["TASK-19 FlushWorker: bounded worker thread, job and reply, classification a..."]
    T20["TASK-20 Reconcile plan: keep my text and reload and reapply"]
    T21["TASK-21 EditingSession core: in-memory recording, history wiring, text Undo..."]
    T22["TASK-22 Structural commands in the session: execute(StructuralRequest), joi..."]
    T23["TASK-23 Debounced off-thread flush in the session: poll, deadline, state, b..."]
    T24["TASK-24 Failure handling without poisoning: outcomes, retry, reconcile, ret..."]
    T25["TASK-25 MC-03 measurement tests: recording latency, flush cost, history memory"]
    T26["TASK-26 Raise the counted test floor and run every local gate"]
    T27["TASK-27 M5 checkpoint in DEVELOPMENT.md with the MC-03 evidence"]
    T28["TASK-28 Push feature/m5-editing-session and open the draft pull request"]
    T29["TASK-29 Push docs/m3-canon-decisions and open its draft pull request"]
    T30["TASK-30 Watch CI of the code pull request (single bounded foreground watch)"]
    T03 --> T04
    T02 --> T05
    T02 --> T06
    T02 --> T07
    T02 --> T08
    T05 --> T08
    T02 --> T09
    T02 --> T10
    T02 --> T11
    T02 --> T12
    T01 --> T13
    T05 --> T14
    T04 --> T15
    T05 --> T15
    T09 --> T16
    T04 --> T17
    T05 --> T18
    T07 --> T18
    T14 --> T18
    T03 --> T19
    T08 --> T19
    T09 --> T19
    T16 --> T19
    T10 --> T20
    T16 --> T20
    T05 --> T21
    T06 --> T21
    T11 --> T21
    T14 --> T21
    T17 --> T21
    T18 --> T21
    T19 --> T21
    T15 --> T22
    T21 --> T22
    T21 --> T23
    T20 --> T24
    T22 --> T24
    T23 --> T24
    T11 --> T25
    T12 --> T25
    T21 --> T25
    T23 --> T25
    T24 --> T26
    T25 --> T26
    T26 --> T27
    T27 --> T28
    T13 --> T29
    T28 --> T30
```

---

## 3. Execution Waves

### Wave 1 — Tech debt and skeletons (tests split, Send probe, docs worktree)

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-01 | Create the docs worktree and record the three M3 canon decisions in the UI bible | m3docs (docs) | ✓ | — |
| TASK-02 | Pure-move split of the editing_session tests and module skeleton for the new files | m5 (code) | ✓ | — |
| TASK-03 | Send assertions for the types the flush worker will move (early probe) | m5 (code) | ✓ | — |

### Wave 2 — Leaf modules and storage additions, in parallel

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-04 | Body::merged returns a Result: no panic on shared identifiers, no dropped section mark | m5 (code) | ✓ | TASK-03 |
| TASK-05 | Manuscript::replace returns ReplaceOutcome; separator_only and replace_shared | m5 (code) | ✓ | TASK-02 |
| TASK-06 | Clock trait, SystemClock and the pure FlushSchedule | m5 (code) | ✓ | TASK-02 |
| TASK-07 | Pure grouping rule for typing, deletion and paste groups | m5 (code) | ✓ | TASK-02 |
| TASK-09 | Library::pending_progress: read-only classification of a pending intent | m5 (code) | ✓ | TASK-02 |
| TASK-10 | Library::retain_unsaved: keep unsaved prose in the conflicts area | m5 (code) | ✓ | TASK-02 |
| TASK-11 | Test-only per-thread counter of storage entry points | m5 (code) | ✓ | TASK-02 |
| TASK-12 | Seeded book fixture generator for the NFR-01 and NFR-02 sizes | m5 (code) | ✓ | TASK-02 |
| TASK-13 | Record the 2026-12-22 canon checkpoint and the Orca statement in DEVELOPMENT.md | m3docs (docs) | ✓ | TASK-01 |

### Wave 3 — Dependent leaf modules

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-08 | Library::flush_manuscript with per-chapter section identity | m5 (code) | ✓ | TASK-02, TASK-05 |
| TASK-14 | ChangeReport, Place and HistoryStep, with inversion for Undo | m5 (code) | ✓ | TASK-05 |
| TASK-15 | Chapter-boundary decision (OQ-01, OQ-02): BoundaryKey and typed refusals | m5 (code) | ✓ | TASK-04, TASK-05 |
| TASK-16 | StorageFailure, FlushState, SessionError and the classification of M5D-07 | m5 (code) | ✓ | TASK-09 |
| TASK-17 | StructuralRequest, command preparation and composite execution with compensation | m5 (code) | ✓ | TASK-04 |

### Wave 4 — History, flush worker and reconcile modules

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-18 | History: grouped entries, 50-group limit, cursor and identity fold-back | m5 (code) | ✓ | TASK-05, TASK-07, TASK-14 |
| TASK-19 | FlushWorker: bounded worker thread, job and reply, classification and recovery on the worker | m5 (code) | ✓ | TASK-03, TASK-08, TASK-09, TASK-16 |
| TASK-20 | Reconcile plan: keep my text and reload and reapply | m5 (code) | ✓ | TASK-10, TASK-16 |

### Wave 5 — Session core

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-21 | EditingSession core: in-memory recording, history wiring, text Undo/Redo, interim flush_and_wait | m5 (code) | — | TASK-05, TASK-06, TASK-11, TASK-14, TASK-17, TASK-18, TASK-19 |

### Wave 6 — Structural commands and off-thread flush (parallel, disjoint files)

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-22 | Structural commands in the session: execute(StructuralRequest), join_at_boundary, run_composite | m5 (code) | ✓ | TASK-15, TASK-21 |
| TASK-23 | Debounced off-thread flush in the session: poll, deadline, state, barrier, fold-back | m5 (code) | ✓ | TASK-21 |

### Wave 7 — Failure handling and MC-03 measurement

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-24 | Failure handling without poisoning: outcomes, retry, reconcile, retry_recovery, close | m5 (code) | ✓ | TASK-20, TASK-22, TASK-23 |
| TASK-25 | MC-03 measurement tests: recording latency, flush cost, history memory | m5 (code) | ✓ | TASK-11, TASK-12, TASK-21, TASK-23 |

### Wave 8 — Local gates and the test floor

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-26 | Raise the counted test floor and run every local gate | m5 (code) | — | TASK-24, TASK-25 |

### Wave 9 — Checkpoint

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-27 | M5 checkpoint in DEVELOPMENT.md with the MC-03 evidence | m5 (code) | — | TASK-26 |

### Wave 10 — Publish: push and draft pull requests

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-28 | Push feature/m5-editing-session and open the draft pull request | m5 (code) | ✓ | TASK-27 |
| TASK-29 | Push docs/m3-canon-decisions and open its draft pull request | m3docs (docs) | ✓ | TASK-13 |

### Wave 11 — CI watch

| Task | Description | Worktree | Parallel | Depends on |
|------|-------------|----------|----------|------------|
| TASK-30 | Watch CI of the code pull request (single bounded foreground watch) | m5 (code) | — | TASK-28 |

---

## 4. Tasks

Worktrees: **CODE** = `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`); **DOCS** = `/home/stesura-dev/stesura-m3docs` (branch `docs/m3-canon-decisions`). Paths below `crates/stesura-core/src/` are shown in full. Spec IDs: FR-nn, NFR-nn, M5D-nn, EC-nn and OQ-M5-nn are those of the spec; MC-01 to MC-03 are the milestone criteria of the long-plan.

### TASK-01 — Create the docs worktree and record the three M3 canon decisions in the UI bible

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-31, FR-32, FR-33, FR-36
**Worktree**: DOCS — `/home/stesura-dev/stesura-m3docs` (branch `docs/m3-canon-decisions`) (created by this task from main; before it runs the path does not exist)
**Files in scope**:
- `git worktree ../stesura-m3docs` (creation only)
- `docs/canon/ui-design-bible.md` (section 4.4 only if needed, sections 6.4 and 10)
**Agent**: ui-designer
**Tech context**: UI design canon (Markdown design bible), GNOME page and chapter typography tokens

**Description**:
Create the worktree from main: `git -C /home/stesura-dev/stesura worktree add -b docs/m3-canon-decisions /home/stesura-dev/stesura-m3docs main` (run from the main checkout; the branch starts at main, not at docs/book-file-format). In that worktree edit only `docs/canon/ui-design-bible.md`: (a) section 6.4 Manuscript page gets a state row "Empty chapter": chapter head (`type.chapter-head`), `page.pad-top`, one empty line, `page.pad-bottom` (FR-31); (b) the top-spacing rule: `page.pad-top` first, then the 4 em above of `type.chapter-head` (FR-32; [ASSUMED] OQ-M5-15: the existing "4 em above" value is kept, only the order is added); (c) the anatomy line "with drop cap on the first" stays for the paginated page, with a statement that the continuous editor does not draw it, marked as a deferred canon gap in the canon's own gap vocabulary, and a matching entry in section 10 Open points owned by the paginated widget (FR-33). Section 4.4 gets one sentence only if 6.4 alone leaves "top of an empty chapter" ambiguous. OQ-M5-30: the token table writes the bottom padding as the combined row `page.pad-top` / `pad-bottom`; do not rewrite that row. No token is invented and no token value changes. Out of scope: DEVELOPMENT.md (TASK-13) and any code.

**Test to write first** (TDD):
```
Write the checks first as a throwaway script in the session scratchpad (not committed) and run it before editing.
red (before): grep -c "Empty chapter" docs/canon/ui-design-bible.md gives 0; section 10 has no drop-cap deferral.
green (after): section 6.4 has an "Empty chapter" row naming type.chapter-head, page.pad-top, "one empty line" and pad-bottom; section 6.4 states page.pad-top and then "4 em above"; 6.4 or 10 carries the gap marker for "drop cap ... paginated widget"; section 10 lists it.
invariants (stay green): the sorted set of token IDs matched by /(page|type|chrome)\.[a-z0-9.-]+/ is identical before and after; the lines "page.pad-top / pad-bottom | 70 px / 90 px" and "type.chapter-head ... 4 em above, 2 em below" are byte-equal; the icon paragraph of section 3 (contains "The drop cap S is an outline, not live text.") is byte-equal; git diff --stat main lists exactly one file.
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed
- [ ] `git -C /home/stesura-dev/stesura-m3docs diff main --name-only` lists only `docs/canon/ui-design-bible.md` (the DEVELOPMENT.md edit is TASK-13)
- [ ] Worktree branch is `docs/m3-canon-decisions` and its merge-base with `main` equals the `main` tip

---

### TASK-02 — Pure-move split of the editing_session tests and module skeleton for the new files

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: NFR-08, NFR-07 (no new dependency); prerequisite of FR-01..FR-30
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session.rs`
- `crates/stesura-core/src/editing_session/tests.rs` (new)
- `crates/stesura-core/src/editing_session/section_identity_tests.rs` (new)
- `crates/stesura-core/src/editing_session/tests/{recording,structural,flush,failure,reconcile,measure}.rs` (new, stubs)
- `crates/stesura-core/src/editing_session/{history,grouping,clock,change_report,boundary,structure,flush_schedule,flush_worker,failure,reconcile}.rs` (new, stubs)
- `crates/stesura-core/src/storage/journal.rs` (mod lines only)
- `crates/stesura-core/src/storage/journal/{text_flush,progress,unsaved}.rs` (new, stubs)
- `crates/stesura-core/src/testing.rs` (mod line only)
- `crates/stesura-core/src/testing/book_fixture.rs` (new, stub)
**Agent**: rust-engineer
**Tech context**: Rust module layout, cfg(test) modules, behaviour-preserving refactor

**Description**:
Commit 1, pure move: move the two inline test modules (`mod tests` at line 294 and `mod section_identity_tests` at line 1515 of `editing_session.rs`) into `editing_session/tests.rs` and `editing_session/section_identity_tests.rs`, byte for byte except the `mod` wrapper. Keep the module names so every test path (`editing_session::tests::...`, `editing_session::section_identity_tests::...`) is unchanged; the DEVELOPMENT.md test table and the counted floor key on them. Commit 2, skeleton: declare every new module of spec section 4.1 as an empty file (module doc comment only, no items) so the later parallel tasks each own a disjoint file and never edit `editing_session.rs` or `journal.rs` just to add a `mod` line: the ten submodules, the six session-level test files under `tests/` (children of `tests.rs`, cfg(test)), the three storage journal files and `testing/book_fixture.rs`. No behaviour change in either commit.

**Test to write first** (TDD):
```
Characterisation, not new behaviour. Before touching code record `cargo test --locked -p stesura-core -- --list` into the scratchpad and keep the lines starting with editing_session:: (expect 38 test names) and the crate total. After commit 1 and again after commit 2 the sorted list must be identical (same 38 names, same total) and `cargo test --locked -p stesura-core editing_session` passes. The first red to observe is "list differs" if any name changed; fix until equal.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] `editing_session.rs` is below 400 lines and every moved test body is unchanged (reviewed as a pure move with `git diff -M`)
- [ ] Empty stub modules compile with no warning; no item is added to any stub
- [ ] Core test count identical before and after (both numbers recorded)

---

### TASK-03 — Send assertions for the types the flush worker will move (early probe)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-23, NFR-07
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/send_assertions.rs` (new)
- `crates/stesura-core/src/lib.rs` (one mod line)
- `crates/stesura-core/src/document/edit.rs` (only if the probe fails: Rc to Arc in the flattening, lines ~47 and ~362)
**Agent**: rust-engineer
**Tech context**: Rust Send/Sync bounds, const assertions, compile_fail doctests

**Description**:
The off-thread flush needs `OpenedBook`, `Manuscript` and `Library` to be `Send`; the assessment found this unverified. Add `send_assertions.rs` with a const block `assert_send::<OpenedBook>()`, `<Manuscript>`, `<Library>` and a `compile_fail` doctest proving the helper rejects `std::rc::Rc<()>` (M5D-14). If the assertion fails to compile, the only known culprit is `Rc<SpanAttributes>` in the transient flattening of `document/edit.rs` (lines ~47, ~362): replace it with `Arc` in this task and nothing else. TASK-19 moves the assertions into `flush_worker.rs` beside `FlushJob` and `FlushReply` and removes this file. Record the probe result in section 6 before closing the task.

**Test to write first** (TDD):
```
Write the const assertion block and the doctest first. Red: if one of the three types is not Send, `cargo build -p stesura-core` fails with "cannot be sent between threads safely" naming the type (the expected first failure, or a pass proving the types are already Send). Doctest: a compile_fail block defining fn assert_send<T: Send>() {} and calling assert_send::<std::rc::Rc<()>>() must be reported as passed (the compile failure is observed). Green: the build passes and `cargo test --locked -p stesura-core --doc` passes.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] Result of the probe (already Send, or Rc replaced) recorded in section 6
- [ ] No new dependency; `Cargo.lock` unchanged

---

### TASK-04 — Body::merged returns a Result: no panic on shared identifiers, no dropped section mark

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-03
**Spec refs**: FR-15, precondition of FR-11, EC-23
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/document/edit.rs`
- `crates/stesura-core/src/storage/journal/merge_change.rs`
- `crates/stesura-core/src/storage/journal/merge_change/tests.rs`
**Agent**: rust-engineer
**Tech context**: document model, reversible Markdown merge, typed errors

**Description**:
Change `Body::merged(left, right)` from `Body` to `Result<Body>` (spec 5.1): `Error::DuplicateIdentifier` when the bodies share an anchor or placeholder (today an `.expect` panic), `Error::ProtectedContent` when the right body opens with a marked section whose mark a merge cannot carry yet (today the mark is silently dropped, MR-20). Propagate through `ChapterMerge::prepare` in `merge_change.rs` (lines ~367 and ~498-506) so prepare refuses with the typed error and writes nothing. The existing call sites in `edit.rs` tests (lines ~1363-1378) take `.unwrap()`. No new public type.

**Test to write first** (TDD):
```
edit.rs tests: left "alpha", right "beta" gives Ok with text "alpha\n\nbeta" (existing expectation). Both bodies containing note anchor id A give Err(DuplicateIdentifier) and no panic. Right = "***\n\nx" (opens with a bare marked section) gives Err(ProtectedContent) and the left body is unchanged. merge_change tests: ChapterMerge::prepare over two chapters sharing an anchor returns the same typed error and the book files are byte-identical before and after (snapshot compare).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] No `.expect` or `unwrap` remains on a data-dependent invariant in `Body::merged`
- [ ] Rustdoc has an `# Errors` section naming both variants

---

### TASK-05 — Manuscript::replace returns ReplaceOutcome; separator_only and replace_shared

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-10, FR-13, FR-14, FR-22, EC-05, EC-24, EC-25, EC-26
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/manuscript.rs`
- `crates/stesura-core/src/editing_session.rs` (mechanical .caret only)
- `crates/stesura-core/src/editing_session/projected_group.rs` (mechanical)
- `crates/stesura-core/src/storage/journal/{tests,fault_matrix,switchover_tests}.rs, the test at text_save.rs line ~921, and any other file whose Manuscript::replace call fails to compile` (about 31 call sites)
**Agent**: rust-engineer
**Tech context**: manuscript projection, Unicode scalar offsets, Arc ptr_eq change detection

**Description**:
Add `ChapterChange { chapter: Uuid, old: Range<usize>, new_len: usize }` and `ReplaceOutcome { caret: Position, changes: Vec<ChapterChange> }` in `manuscript.rs`; `Manuscript::replace` returns `Result<ReplaceOutcome>` (error set and all-or-nothing behaviour unchanged; an empty `changes` means nothing changed). Add `pub(crate) fn separator_only(&self, start, end) -> Option<(Uuid, Uuid)>` (start is the end of a chapter and end the start of the next) and `pub(crate) fn replace_shared(&mut self, from: &Arc<ChapterDocument>, to: &Arc<ChapterDocument>)` (replaces the chapter that is the same allocation; used by the fold-back of M5D-06). Adopt OQ-02 as written: a selection across chapters removes the text, keeps every chapter and title, and empties interior chapters; FR-14: no replacement removes the virtual newline. Fix call sites compile-driven (`.caret`). Do not edit production code of `text_save.rs` (TASK-08 owns it) and do not edit any file in another task's scope of this wave or the next; if a call site lives there, log a section 6 entry and stop for the orchestrator.

**Test to write first** (TDD):
```
Chapters c1="ab", c2="cd", c3="ef". replace((c1,1),(c3,1),"X") returns Ok; changes list c1 (old 1..2, new_len 2), c2 (old 0..2, new_len 0), c3 (old 0..1, new_len 1); still 3 chapters with ids and titles unchanged; texts "aX", "", "f". Replace of an equal range with equal text gives empty changes. replace((c1,2),(c2,0),"") (exactly the separator) gives empty changes and an unchanged manuscript (FR-14). replace((c1,2),(c2,0),"Q") gives c1 = "abQ", c2 unchanged. separator_only((c1,2),(c2,0)) == Some((c1,c2)); separator_only((c1,1),(c2,0)) == None. replace_shared(from = Arc of c2, to) makes c2 ptr_eq to to while c1 and c3 stay ptr_eq to their originals; an unrelated Arc leaves the manuscript unchanged. The 11 existing manuscript tests and all journal tests calling replace stay green.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] `Manuscript::replace` Rustdoc states the outcome and the OQ-02 policy as a documented rule, not an interim note

---

### TASK-06 — Clock trait, SystemClock and the pure FlushSchedule

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-04, FR-16, NFR-05, NFR-09
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/clock.rs`
- `crates/stesura-core/src/editing_session/flush_schedule.rs`
**Agent**: rust-engineer
**Tech context**: injectable monotonic clock, debounce policy, deterministic time tests

**Description**:
`clock.rs`: `pub trait Clock: Send + Sync { fn now(&self) -> Instant }`, `SystemClock`, and a `#[cfg(test)] pub(crate)` manual clock with `advance(Duration)` in the same file (location deviation from the spec, section 6). `flush_schedule.rs`: pure policy over `Instant` values passed in, with no clock access: `note_edit(now)`, `due_at() -> Option<Instant>` = min(last_edit + 800 ms, first_unflushed + 5000 ms), inclusive at 5000 ms (OQ-M5-32); retry at +800 ms after a failure, then every 800 ms (M5D-08); `suspend()`/`resume()` for external change and unrecoverable; `clear()` on a durable flush; dirty query. No thread and no I/O.

**Test to write first** (TDD):
```
Manual clock at t0. note_edit(t0) gives due_at == t0+800ms. note_edit(t0+500) gives t0+1300. Continuous edits every 500 ms: after the edit at t0+4600 due_at == t0+5000 (cap from the first unflushed edit) and at t0+5000 the schedule reports due (inclusive). clear() gives due_at None and not dirty. record_failure(t) gives due_at == t+800, repeated after each next failure; suspend() gives None until resume(). SystemClock::now is monotonic (two reads, second >= first). No test sleeps (NFR-09).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] Zero `thread::sleep` in these tests

---

### TASK-07 — Pure grouping rule for typing, deletion and paste groups

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-03, FR-04, FR-05, NFR-09, EC-10 to EC-15
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/grouping.rs`
**Agent**: rust-engineer
**Tech context**: undo grouping policy as a pure function, Unicode whitespace

**Description**:
Implement M5D-05 as a pure function: given the open group's shape (kind Typing, Deletion or Single; caret after the last edit; last edit time; whether the last scalar ended a word) and the new edit's shape (kind, start position, time, replacement text, selection non-empty) answer Extend or Close. Rules: same kind, contiguous with the group's caret, strictly less than 1000 ms since the previous edit (1000 ms closes, OQ-M5-04); a whitespace scalar ends the word, joins the current group and the next scalar opens a new one, where whitespace means any Unicode whitespace including U+00A0 and U+3000 and not punctuation (OQ-M5-23); a replacement holding a line feed, a paste, and typing over a non-empty selection are each a group of their own; consecutive single-scalar deletions in the same direction at a contiguous caret coalesce, while Backspace then Delete at the same caret and a multi-scalar deletion do not (OQ-M5-23). It reads no clock; times are arguments.

**Test to write first** (TDD):
```
Table-driven, no sleeps. Typing "a" at t=0 then "b" at t=999 gives Extend; "b" at t=1000 gives Close. "ab" then " " gives Extend (the space joins), then "c" gives Close, so "ab cd" forms groups ["ab ", "cd"] (EC-11). A non-contiguous caret gives Close (EC-12). Replacement "x\ny" is a Single group and the next typing edit closes it (EC-13). A paste after typing under 1 s gives Close and the paste is Single (EC-15). 30 single Backspaces 100 ms apart at contiguous carets all Extend into one Deletion group; typing afterwards gives Close (EC-14). Backspace then Delete at the same caret gives Close. U+00A0 ends a word; "," does not.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-08 — Library::flush_manuscript with per-chapter section identity

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02, TASK-05
**Spec refs**: FR-19, FR-22, NFR-06, NFR-10, EC-42, EC-44
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/storage/journal/text_flush.rs`
- `crates/stesura-core/src/storage/journal/text_save.rs` (decision site only, plus its tests that need updating)
**Agent**: rust-engineer
**Tech context**: journaled multi-file write, section identity (MR-08), baseline verification

**Description**:
Change `SectionIdentity` in `text_save.rs` to `{ Assign, Keep, AssignOnly(&HashSet<Uuid>) }` (`Copy` kept) so the decision in `build_document_intent` becomes a per-chapter lookup; no new function in `text_save.rs`. In `text_flush.rs` add `pub(crate) fn Library::flush_manuscript(&self, opened: &mut OpenedBook, manuscript: &Manuscript, identify: &HashSet<Uuid>) -> Result<()>`: the text save the worker calls, assigning section identity only to chapters in `identify` and writing the others as they are (chapters whose content came from Undo or Redo). Errors exactly those of `save_manuscript`, with an `# Errors` section. Baseline verification runs first and is not weakened or moved (NFR-10); only files whose bytes differ are written (NFR-06).

**Test to write first** (TDD):
```
Fixture book of 3 chapters; chapter 2 edited to contain a bare section break. flush_manuscript(identify={c2}) writes exactly one chapter file (c2), every other file is byte-identical (snapshot compare), and the written c2 carries an assigned section identity. The same manuscript with identify={} writes c2 without assigning identity. Equal prose with any identify set writes nothing. An external edit of chapter 3 before the call gives Err(ExternalChange) and no file written. A fault at each existing fault point gives the same error kinds as save_manuscript (fault-matrix style, thread-local seam on the test thread).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] `git diff` removes zero `verify` calls (NFR-10)

---

### TASK-09 — Library::pending_progress: read-only classification of a pending intent

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-25, FR-27, EC-30, EC-31, EC-35
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/storage/journal/progress.rs`
- `crates/stesura-core/src/storage/journal/replay.rs` (visibility of the destination-state helper only)
**Agent**: rust-engineer
**Tech context**: journal replay, destination states, book lock

**Description**:
Add `PendingProgress { applied, pending, diverged }` and `pub(crate) fn Library::pending_progress(&self, id) -> Result<Option<PendingProgress>>`: under the book lock, read the pending intent (if any) and count destinations that already hold their after text, those still holding their before text, and those holding something else, using the destination states replay already computes. It writes and removes nothing. `None` when nothing is pending. Errors: `CorruptJournal` for an untrusted record (left in place), `UnsupportedVersion`, `Io`. Only widen visibility in `replay.rs`; no behaviour change there.

**Test to write first** (TDD):
```
With the existing fault helpers: (1) clean book gives Ok(None). (2) A fault after staging and before any publish gives Some{applied:0, pending:n, diverged:0}. (3) A fault after the first of two chapter files is published gives Some{applied:1, pending:1}. (4) A destination changed to a third text gives diverged:1. (5) A corrupt intent file gives Err(CorruptJournal) and the file is byte-identical afterwards. Calling twice returns the same result, the pending intent still exists, and no file under the book changed.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-10 — Library::retain_unsaved: keep unsaved prose in the conflicts area

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-26, EC-38, EC-39
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/storage/journal/unsaved.rs`
- `crates/stesura-core/src/storage/journal/retained.rs` (visibility only)
**Agent**: rust-engineer
**Tech context**: no-clobber retained copies, conflicts area, record.toml

**Description**:
Add `pub fn Library::retain_unsaved(&self, opened: &OpenedBook, manuscript: &Manuscript) -> Result<Vec<RetainedCopy>>`: every chapter of `manuscript` that differs from `opened` is copied no-clobber into `conflicts/<fresh id>/manuscript/<chapter>.md` with reason `Diverged` (disk holds a third text) or `NotApplied` (disk still holds the baseline), then `record.toml`, through the existing `retained::retain`. It never writes a chapter file, the manifest or the journal, and the copies are readable with `retained_copies` and `read_retained`. Errors: `InvalidStructuralEdit` (chapter set differs from `opened`), `CorruptJournal` (conflicts is a symlink or not a directory), `ExternalChange` (a retained path already holds other bytes), `Serialization`, `Io`. No on-disk format change; `RetentionReason` gains no value.

**Test to write first** (TDD):
```
Book of 2 chapters; the manuscript changes chapter 1 only and the disk is untouched: one RetainedCopy with reason NotApplied whose bytes equal the manuscript text of chapter 1; chapter files and manifest byte-identical before and after. With chapter 1 externally changed to a third text the reason is Diverged. A different file already at the retained path gives Err(ExternalChange) and nothing is overwritten (EC-38). conflicts as a symlink gives Err(CorruptJournal). A chapter set differing from opened gives Err(InvalidStructuralEdit). read_retained returns the saved text.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-11 — Test-only per-thread counter of storage entry points

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-01, NFR-01
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/storage/journal/lock.rs`
- `crates/stesura-core/src/storage.rs`
**Agent**: rust-engineer
**Tech context**: cfg(test) instrumentation, thread-local counters

**Description**:
Add a `#[cfg(test)]` thread-local counter incremented by `lock_book` and `Library::load`, with `pub(crate)` `storage_calls_on_this_thread()` and `reset_storage_calls()`, so recording tests can assert zero storage calls on the recording thread (the worker's calls are counted on its own thread). A non-test build is unchanged (check that `cargo build --release -p stesura-core` shows no new symbol).

**Test to write first** (TDD):
```
Test in lock.rs: reset the counter; Library::load on a temp book gives counter >= 1 on this thread; reset again and make no call gives 0. A call made from a spawned thread does not change this thread's counter (spawn, load there, join, assert 0 here).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-12 — Seeded book fixture generator for the NFR-01 and NFR-02 sizes

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-30, NFR-01, NFR-03
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/testing/book_fixture.rs`
- `crates/stesura-core/src/markdown/performance.rs` (use the shared generator; assertions and numbers unchanged)
**Agent**: test-writer-fixer
**Tech context**: deterministic synthetic fixtures, cfg(test) support module

**Description**:
Move the existing seeded 150,000-word generator out of `markdown/performance.rs` into `testing/book_fixture.rs` as `generate(FixtureSpec { chapters, words_per_chapter, seed }) -> Result<Vec<ChapterText>, FixtureMismatch>` and let `performance.rs` call it (AGENTS.md 2.2: the second caller asks the owner). The generator refuses when generated chapter or word counts differ from the spec. Provide two named sizes: NFR-01 (100 chapters, 150,000 words) and NFR-02/NFR-03 (100 chapters, 200,000 words). The 500-card part of the parent NFR-02 does not exist in the core and is out of scope (OQ-M5-10). Synthetic data only.

**Test to write first** (TDD):
```
generate(100 chapters, 1500 words, seed 7) twice gives identical output (determinism). The NFR-01 constant yields exactly 100 chapters and 150,000 words (count check). A spec whose counts cannot be met (3 chapters, 10 words, request 1000) gives Err(FixtureMismatch). The assertions and thresholds of markdown/performance.rs are unchanged and still pass with the shared generator.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-13 — Record the 2026-12-22 canon checkpoint and the Orca statement in DEVELOPMENT.md

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-34, FR-35, FR-36
**Worktree**: DOCS — `/home/stesura-dev/stesura-m3docs` (branch `docs/m3-canon-decisions`)
**Files in scope**:
- `DEVELOPMENT.md` (append only, end of file)
**Agent**: ui-designer
**Tech context**: project checkpoint prose; no code

**Description**:
Append one dated checkpoint (2026-12-22) at the end of `DEVELOPMENT.md` in the existing checkpoint style: the three owner decisions (empty chapter: head + `page.pad-top` + one empty line + `page.pad-bottom`; top spacing: `page.pad-top` then 4 em; drop cap deferred to the paginated widget), source "owner decision of 2026-12-22", a pointer to the bible sections changed in TASK-01, the statement that Orca was tested locally by the owner for the spikes (no date and no details beyond that, OQ-M5-16), that IBus and AT-SPI readback were not performed, UAT gates at 0 of 6, and no CI or UAT result claimed. Earlier checkpoints are untouched.

**Test to write first** (TDD):
```
Checks first (scratchpad script): `git diff --numstat main -- DEVELOPMENT.md` must show 0 deleted lines (append only). Red before: grep for "2026-12-22" and "Orca" in the appended region finds nothing. Green after: the new heading carries 2026-12-22 and names all three decisions and the source; the text contains "Orca" with "locally" and "spikes"; "IBus" and "AT-SPI" with "not performed"; "0 of 6"; and no phrase claiming a CI or UAT pass.
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed
- [ ] `git diff main --name-only` in the docs worktree lists only `docs/canon/ui-design-bible.md` and `DEVELOPMENT.md`

---

### TASK-14 — ChangeReport, Place and HistoryStep, with inversion for Undo

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-05
**Spec refs**: FR-06, FR-10, OQ-M5-05
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/change_report.rs`
**Agent**: rust-engineer
**Tech context**: change report in Unicode scalar ranges, forward and inverse change lists

**Description**:
Define `ChangeReport { chapters: Vec<ChapterChange>, structure_changed: bool }`, `Place { chapter: Uuid, range: Range<usize> }`, `HistoryStep { caret: Position, place: Place, report: ChangeReport }` and the pure functions the history needs: build a report from a `ReplaceOutcome`; invert a forward change list for Undo (entries are in application order with ranges in the coordinates left by the previous entry, so the inverse is the reversed list with old and new swapped); derive the affected Place (the changed range in the first touched chapter, in scalars) for Undo and Redo. `ChapterChange` stays in `manuscript.rs` and is re-exported. Derives per spec 5.1.

**Test to write first** (TDD):
```
Forward [c1 old 1..2, new_len 2] (one scalar replaced by two) inverts to [c1 old 1..3, new_len 1]; applying forward then inverse to the lengths returns the original. A two-entry cross-chapter list inverts in reverse order. Place of a typing edit "X" at c1 offset 3 is Place{c1, 3..4}; of a deletion of 2 scalars at c1 offset 5 is Place{c1, 5..5} (empty range at the join). structure_changed is false for text-only reports and true for a report built for a merge. Unicode: an inserted "e\u{301}" counts 2 scalars.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-15 — Chapter-boundary decision (OQ-01, OQ-02): BoundaryKey and typed refusals

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-04, TASK-05
**Spec refs**: FR-11, FR-12, FR-13, FR-14, FR-15, EC-06, EC-07, EC-20 to EC-27, OQ-M5-29
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/boundary.rs`
**Agent**: rust-engineer
**Tech context**: chapter merge preconditions, OQ-01 and OQ-02 policy, typed domain outcomes

**Description**:
Pure decision module with no session state: `BoundaryKey { retained, removed }`, `BoundaryRefusal { TitledChapter, MarkedSection }`, `decide(manuscript, manifest, start, end)` and `refusal(manifest, manuscript, key)`. A key exists only when the range is exactly one virtual separator (via `Manuscript::separator_only`), including Delete at the end of the previous chapter with the same key (OQ-M5-07); no key for the first or last chapter or a single-chapter book (EC-06, EC-07), for a separator plus text on either side (EC-25, an ordinary OQ-02 deletion), or for typing over exactly a separator (EC-26). `refusal` returns `TitledChapter` when the chapter that would be absorbed has a title (manifest only, no storage access), else `MarkedSection` when its body opens with a marked section; when both apply `TitledChapter` wins ([ASSUMED] OQ-M5-29b). A key whose chapters are not adjacent in manifest order yields `InvalidLocation` (EC-27).

**Test to write first** (TDD):
```
c1="ab", c2="cd" (untitled), c3 titled. Range ((c1,2),(c2,0)) gives a key{retained c1, removed c2} and refusal None. Range ((c2,2),(c3,0)) gives a key and Some(TitledChapter). c2 opening with a marked section and untitled gives Some(MarkedSection); titled and marked gives TitledChapter. Range ((c1,1),(c2,0)) gives no key. Single-chapter book, Backspace at offset 0, gives no key; the start of the first chapter gives no key. A key for non-adjacent chapters returns Err(InvalidLocation).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-16 — StorageFailure, FlushState, SessionError and the classification of M5D-07

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-09
**Spec refs**: FR-25, FR-27, EC-28 to EC-33, EC-35, OQ-M5-31
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/failure.rs`
**Agent**: rust-engineer
**Tech context**: typed failure classification, Arc<Error> causes, user-safe Display

**Description**:
Define `StorageFailure { ExternalChange, NothingWritten{cause: Arc<Error>}, PartiallyPublished{recovered}, RecoveryRequired{recovered}, Unrecoverable{cause: Arc<Error>} }` (Clone), `FlushState { Clean, Dirty, Failed(StorageFailure) }` (Clone), `SessionError { Rejected(Error), Storage(StorageFailure) }` and the classification used on the worker: input is the `Error` of the failed write plus the `PendingProgress` probe result and whether replay kept both versions; output follows M5D-07 (nothing pending and nothing published gives NothingWritten, or ExternalChange when the cause is ExternalChange or replay kept both; pending with applied >= 1 gives PartiallyPublished; pending with applied == 0 gives RecoveryRequired; unreadable manifest or failed recovery gives Unrecoverable). [ASSUMED, OQ-M5-31] `Display` for both types states the outcome with no path and no manuscript text. No `Error` variant is added or removed (M5D-12).

**Test to write first** (TDD):
```
Table: (Err(ExternalChange), None) gives ExternalChange. (Err(Io), None) gives NothingWritten with the cause kept. (Err(Io), Some{applied:1,pending:1}) gives PartiallyPublished{recovered:false} before recovery runs. (Err(RecoveryRequired), Some{applied:0}) gives RecoveryRequired. (Err(CorruptJournal), _) gives Unrecoverable. Replay KeptBoth gives ExternalChange. Cloning a StorageFailure keeps the same Arc cause (Arc::ptr_eq). format!("{}") of every variant contains neither the temp dir path nor "manuscript/". The requires-reopen helper is true only for Unrecoverable.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-17 — StructuralRequest, command preparation and composite execution with compensation

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-04
**Spec refs**: FR-07, FR-08, FR-15, EC-08, EC-23, EC-37
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/structure.rs`
**Agent**: rust-engineer
**Tech context**: structural commands (rename, reorder, delete, split, merge), compensation without a storage transaction

**Description**:
Define `StructuralRequest { Rename, Reorder, Delete, Split, Merge }` and `CompositeStep { Text{start,end,text}, Structure(StructuralRequest) }` (spec 5.1), plus `prepare(request, library, book) -> Result<StructuralCommand, Error>` against the current durable book (errors: InvalidLocation, InvalidTitle, InvalidStructuralEdit including deleting the last chapter, ProtectedContent and DuplicateIdentifier from `Body::merged`). Also the composite engine (M5D-13), pure over explicit arguments: steps run in order; each structural step is preceded by a flush of the earlier text steps through a barrier closure supplied by the caller; when a step fails, the applied steps are reverted in reverse order (text in memory, structure through its own `revert`), the reverted text is written back, and history is not touched. An empty step list returns `Ok(None)` without calling the barrier (EC-08). No `Mutex` and no trait object unless a closure cannot express it. The `impl EditingSession` that wires this in is TASK-22.

**Test to write first** (TDD):
```
Temp book of 3 chapters and a recording barrier closure: prepare(Delete{only chapter}) gives Err(InvalidStructuralEdit); prepare(Rename{c1, Some("T")}) gives Ok; prepare(Merge) over bodies sharing an anchor gives Err(DuplicateIdentifier). Composite [text edit in c1, Split c1 at 1] with all steps succeeding returns the applied steps in order and the barrier ran once before the split. A composite whose second step splits a missing chapter gives Err(InvalidLocation) and the text step is reverted: the in-memory manuscript equals the original and the book files are byte-identical to before the call (FR-08). Empty list gives Ok(None) and barrier call count 0.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-18 — History: grouped entries, 50-group limit, cursor and identity fold-back

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-05, TASK-07, TASK-14
**Spec refs**: FR-02, FR-03, FR-05, FR-06, FR-09, FR-22, EC-16, EC-17, EC-19
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/history.rs`
**Agent**: rust-engineer
**Tech context**: undo and redo history model, Arc-shared manuscript snapshots, ptr_eq fold-back

**Description**:
`History` with no storage access: closed groups, one open group, cursor, entry shape (`steps: Vec<Step>` with `Step::Text{before, after}` and `Step::Structure(Box<StructuralCommand>)`, `caret_before`, `caret_after`, forward `changes`, kind, last edit time). It applies the `grouping` rule to extend or close the open group; keeps at most 50 closed groups and evicts the oldest when a 51st closes (M5D-04, FR-02); truncates the redo branch when a new group opens after Undo (EC-17); Undo and Redo close the open group first and return the entry's carets, place and report (inverse list for Undo, forward for Redo); and the fold-back: replace every chapter of every stored state that is `Arc::ptr_eq` to a saved snapshot chapter with the chapter the save left in the book (M5D-06, through `replace_shared`). This replaces the private `HISTORY_LIMIT` edit-count semantics (OQ-M5-02).

**Test to write first** (TDD):
```
Insert 50 typing groups separated by 1000 ms pauses: 50 undos succeed and the 51st returns None. Closing a 51st group keeps the undo count at 50 and drops the oldest (EC-16). Typing "ab", " ", "cd" quickly gives 2 groups; one undo removes "cd", the next removes "ab " (EC-11). Undo while a group is open closes it and returns the caret before its first edit and the Place of its range (EC-19). Undo twice then a new edit: redo returns None (EC-17). Fold-back: two stored states share chapter Arc A; after fold_back(A to A') both reference A' (ptr_eq) and an unrelated chapter B is untouched. Sharing: 50 groups over a 100-chapter manuscript hold at most one new chapter allocation per touched chapter per group (Arc::ptr_eq / strong_count).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-19 — FlushWorker: bounded worker thread, job and reply, classification and recovery on the worker

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-03, TASK-08, TASK-09, TASK-16
**Spec refs**: FR-17, FR-18, FR-21, FR-23, FR-25, FR-27, NFR-02, EC-40
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/flush_worker.rs`
- `crates/stesura-core/src/send_assertions.rs` (deleted)
- `crates/stesura-core/src/lib.rs` (remove the mod line added in TASK-03)
**Agent**: rust-engineer
**Tech context**: std::thread, sync_channel(1), ownership transfer of &mut OpenedBook, Send, panic propagation

**Description**:
The only `std::thread` of the core (M5D-01, M5D-14, M5D-15). `FlushJob { generation, library: Library, book: OpenedBook, snapshot: Manuscript, identify: HashSet<Uuid>, hooks (cfg(test)) }` over `sync_channel(1)` and `FlushReply { generation, book: Option<OpenedBook>, snapshot, result: Result<(), StorageFailure> }` over a plain channel. The worker calls `flush_manuscript`; on failure it runs `pending_progress`, classifies (TASK-16) and, for the two pending kinds, runs `recover_pending` and reloads the book at once (FR-27), returning the book home. Dropping the job sender ends the loop; shutdown joins the thread; a disconnected reply channel (worker panic, EC-40) is reported as `Unrecoverable` with the book lost, and the panic is neither caught nor hidden. Move the `assert_send` const block of TASK-03 here and extend it to `FlushJob`, `FlushReply` and `StorageFailure`, keeping the `compile_fail` doctest; delete `send_assertions.rs` and its `lib.rs` line. Test hooks (cfg(test)): `FlushHooks { fail_at: Option<usize>, gate: Option<mpsc::Receiver<()>> }`; the worker arms `fault::fail_at` on its own thread and waits on the gate before writing. Ownership of the book is the exclusion; no lock (FR-21). This task builds the worker standalone; session integration is TASK-21 and TASK-23.

**Test to write first** (TDD):
```
Worker tests with no session: (1) a job for a book with one edited chapter gives reply Ok, the book returned, only that chapter file changed. (2) A job with a gate: the send returns at once, try_recv shows no reply yet, then the gate is released and the reply arrives (no sleep). (3) hooks.fail_at at the point after the first of two files gives a classified PartiallyPublished{recovered:true}, the returned book freshly loaded, and both files hold the session text. (4) External change before the job gives ExternalChange with the book returned unchanged. (5) A worker panic simulated by a test hook makes the next receive report disconnection, surfaced as Unrecoverable. (6) Dropping an idle worker joins the thread. (7) The const assertion compiles and the compile_fail doctest passes.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] `send_assertions.rs` no longer exists and `lib.rs` no longer declares it

---

### TASK-20 — Reconcile plan: keep my text and reload and reapply

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-10, TASK-16
**Spec refs**: FR-26, EC-38, EC-39, OQ-M5-09, OQ-M5-26
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/reconcile.rs`
**Agent**: rust-engineer
**Tech context**: per-chapter three-way reconcile, conflicts area, no silent re-baseline

**Description**:
Plan and sequencing of M5D-09 over explicit arguments: `Reconcile { KeepMine, ReloadAndReapply }`, `Reconciled { KeptMine{retained}, Reapplied{conflicts} }`, `ChapterConflict { chapter, retained }`. KeepMine: `retain_unsaved` for every chapter changed since the last durable state, then a fresh load; the in-memory manuscript afterwards is the disk text and the session text lives in the retained copy ([ASSUMED] OQ-M5-26). ReloadAndReapply: load again; per chapter UUID take the session's text where only the session changed it, the disk's text where only the disk changed it, and where both changed keep the disk text in the book and retain the session text as a `ChapterConflict`; a chapter removed on disk that the session changed is a conflict (EC-39). Either choice returns what the session needs to clear its history. Failures return `StorageFailure` and leave the inputs unchanged. It never re-baselines silently and never overwrites an externally changed file.

**Test to write first** (TDD):
```
Book c1,c2,c3 with disk baseline B. Session changed c1 only and the disk changed c3 only: ReloadAndReapply yields session c1 and disk c3, no conflicts, and the c3 file is byte-identical to the external version. Both changed c2: conflicts [c2], the book holds disk c2 and the retained copy holds session c2 (read_retained). The external writer removed c2 which the session changed: a conflict for c2 and nothing dropped (EC-39). KeepMine: retained copies for c1 only, chapter files byte-identical to the external state, resulting manuscript equals disk text. A retained path already holding other bytes gives Err(ExternalChange) with the inputs unchanged (EC-38).
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-21 — EditingSession core: in-memory recording, history wiring, text Undo/Redo, interim flush_and_wait

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-05, TASK-06, TASK-11, TASK-14, TASK-17, TASK-18, TASK-19
**Spec refs**: FR-01, FR-02, FR-03, FR-04, FR-05, FR-06, FR-09, FR-10, FR-13, FR-14, NFR-01, NFR-09, EC-01 to EC-04, EC-12 to EC-19, EC-26
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session.rs`
- `crates/stesura-core/src/editing_session/projected_group.rs`
- `crates/stesura-core/src/editing_session/flush_worker.rs` (interim flush_and_wait impl block only)
- `crates/stesura-core/src/editing_session/structure.rs` (move of the legacy execute impl block only)
- `crates/stesura-core/src/editing_session/tests.rs`
- `crates/stesura-core/src/editing_session/tests/recording.rs`
- `crates/stesura-core/src/editing_session/section_identity_tests.rs`
- `src/ui/smoke/projected_group.rs` (3 call sites)
**Agent**: rust-engineer
**Tech context**: session facade, ownership of the live Manuscript, injected clock, history grouping, GTK smoke call sites

**Description**:
Rewrite the facade (about 290 production lines today) per spec 5.1 and 5.2. Define all private fields up front (`book: BookSlot { Home, Away, Lost }`, `live: Manuscript`, `manifest`, `history: History`, `identify`, `schedule`, `state: FlushState`, `worker`, `clock`); remove `failed: bool` and `book()`; add `open_with_clock`, `manuscript()`, `manifest()`, `close_group()`. `replace(TextEdit) -> Result<EditOutcome>`, `replace_projected(.., source)`, `replace_projected_batch`, `begin_projected_group` and `commit_projected_group(.., source)` (with `into_candidate` compared to the live manuscript, not a fresh `from_book`) record in memory only, never call storage, and return the caret and a ChangeReport (`Unchanged` for a no-op: no entry, redo kept, EC-03). `undo` and `redo` return `Result<Option<HistoryStep>, SessionError>`; text-only entries never touch storage; structural steps use the existing apply and revert behind a flush-and-wait barrier. Capability code lives in the submodule that owns it: put the interim synchronous `flush_and_wait` (calls `Library::flush_manuscript` on the session thread, no worker use yet) in `flush_worker.rs` as an `impl EditingSession` block, and move the legacy `execute(StructuralCommand)` (signature unchanged for now) into `structure.rs`, so TASK-22 and TASK-23 own those files and never touch the facade. Rewrite the tests of `tests.rs` and `section_identity_tests.rs` that pinned synchronous persistence to call `flush_and_wait()` before asserting on disk; delete none (OQ-M5-12). Update the three smoke call sites `Manuscript::from_book(session.book())` to `session.manuscript()`; the stdout of `--smoke` must stay equal to `tests/golden/smoke-en.txt`. Recording errors are validation errors only; `Error::StaleProjection` kept.

**Test to write first** (TDD):
```
tests/recording.rs with the manual clock and the TASK-11 counter reset before each case: (1) open a 3-chapter book, reset the counter, 100 typed edits give counter == 0 on this thread and zero files changed on disk (FR-01). (2) Type "ab", advance 999 ms, type "c": one group; after 1000 ms: two groups (FR-04). (3) Replacing a range with equal text gives EditOutcome::Unchanged and keeps redo (EC-03). (4) Type then undo gives a HistoryStep with the caret before the group, the typed range as place and the inverse report; redo returns the forward report (FR-06, FR-10). (5) An invalid location gives Err and the open group stays open (EC-18). (6) 51 closed groups give exactly 50 undos then None (FR-02). (7) Typing over a cross-chapter selection keeps chapters and titles in one group (FR-13, EC-24); deleting exactly the separator changes nothing (FR-14); typing over exactly a separator inserts at the end of the first chapter (EC-26). (8) After flush_and_wait the chapter file holds the text, and a second flush_and_wait writes nothing. The rewritten original tests pass with their names unchanged.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] `cargo check --locked -p stesura` builds with the smoke call sites changed; if the GTK build is impossible on the host, record the limitation and do not claim a smoke result
- [ ] `editing_session.rs` contains no `std::thread` and no storage call outside `open`

---

### TASK-22 — Structural commands in the session: execute(StructuralRequest), join_at_boundary, run_composite

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-15, TASK-21
**Spec refs**: FR-05, FR-07, FR-08, FR-11, FR-12, FR-15, FR-21, EC-08, EC-20 to EC-23, EC-27, EC-36, EC-37, EC-43
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/structure.rs`
- `crates/stesura-core/src/editing_session/boundary.rs`
- `crates/stesura-core/src/editing_session/tests/structural.rs`
- `crates/stesura-core/src/editing_session/tests.rs` (move or rewrite the structural tests only)
**Agent**: rust-engineer
**Tech context**: composite history entries, barrier flush, merge at a chapter boundary, compensation

**Description**:
In the capability files add the `impl EditingSession` blocks (the facade is not touched): `execute(StructuralRequest) -> Result<Option<HistoryStep>, SessionError>` (closes the open group, barrier through `flush_and_wait`, prepare against the now-durable book, apply, record one entry, rebuild the live manuscript from the book, `None` for a request that changes nothing); `join_at_boundary(BoundaryKey) -> Result<BoundaryOutcome, SessionError>` (close the group; refusal check on the manifest cache first so a titled chapter forces no barrier flush; barrier; merge as one entry with the caret at the join; `Refused(..)` leaves memory, files and history unchanged); `run_composite(Vec<CompositeStep>)` as one entry and one Undo step with compensation on failure (M5D-13); and the boundary interception in the text path (`replace` returns `EditOutcome::BoundaryKey` through `boundary::decide` before recording). A storage failure in the barrier returns `SessionError::Storage` with memory and history as before the call. Move or rewrite the structural tests of `tests.rs` into `tests/structural.rs` for the new signature; delete none.

**Test to write first** (TDD):
```
tests/structural.rs: (1) 2 chapters, c2 untitled: replace over exactly the separator gives BoundaryKey; join_at_boundary gives Joined(step) with the caret at the old end of c1; one undo restores both chapters, ids, texts and the book bytes (EC-20, FR-11). (2) The Delete-at-end variant gives the same key and merge (EC-21). (3) c2 titled gives Refused(TitledChapter), files byte-identical, can_undo unchanged, and the storage counter shows no barrier flush (EC-22, FR-12). (4) Bodies sharing an anchor give Err(Rejected(DuplicateIdentifier)), no panic, nothing changed (EC-23). (5) A key for non-adjacent chapters gives Rejected(InvalidLocation) (EC-27). (6) Composite [text edit c1, rename c2, split c1] is one entry; one undo reverses all three and one redo replays them (FR-07). (7) A composite whose last step fails leaves disk bytes, manuscript and history equal to their pre-call state (FR-08, EC-37); an empty composite gives Ok(None) and the barrier did not run (EC-08). (8) execute while the flush state is Failed(ExternalChange): the barrier retries and returns Storage(ExternalChange) with nothing changed (EC-36). (9) The mixed structural Undo/Redo chronology tests of the old suite pass with the new signatures.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] `editing_session.rs` is untouched by this task (`git diff --stat` does not list it)

---

### TASK-23 — Debounced off-thread flush in the session: poll, deadline, state, barrier, fold-back

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-21
**Spec refs**: FR-16, FR-17, FR-18, FR-20, FR-21, FR-22, FR-29, NFR-05, NFR-06, NFR-09, EC-02, EC-41 to EC-44
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/flush_worker.rs` (replace the interim impl block)
- `crates/stesura-core/src/editing_session/flush_schedule.rs` (accessors only, if missing)
- `crates/stesura-core/src/editing_session/tests/flush.rs`
- `crates/stesura-core/src/editing_session/section_identity_tests.rs` (worker-based cases only)
**Agent**: rust-engineer
**Tech context**: pump-model scheduling, worker ownership transfer, FlushState, section identity fold-back

**Description**:
Replace the interim synchronous flush with the worker (M5D-01, M5D-02): `poll(&mut self) -> &FlushState` (drain a finished reply, fold back, start a due flush; never blocks), `next_flush_deadline() -> Option<Instant>`, `flush_state()` and `flush_and_wait()` (blocks on the in-flight job, then flushes newer edits; returns `Ok` only when every earlier edit is durable; does not close the group). At most one job in flight and none queued: edits during a flush only mark dirty, so one further flush with the latest snapshot follows (FR-18). The book is `Away` while a job runs; Undo and Redo of text entries stay in memory (EC-42); structural entry points wait for the reply first (EC-43). On success: fold identified chapters back into the live manuscript and every history state (FR-22, M5D-06), clear `identify` for the written chapters, set Clean or Dirty. The generation number is checked on receipt (a mismatch is reported as Unrecoverable and never applied). Only chapters whose content came from a recorded edit enter `identify`. Failure paths, reconcile, retry and close are TASK-24; here a failed reply only sets `Failed(..)` and keeps book and prose. The facade is not touched; if an accessor is missing, add it as a `pub(super)` method in the owning submodule and log it in section 6.

**Test to write first** (TDD):
```
tests/flush.rs with the manual clock and the gate hook (no sleeps): (1) Type, advance 800 ms, poll: a job starts and the state is Dirty while it runs; after the gate is released and poll runs, the state is Clean and exactly one chapter file was written, all others byte-identical (FR-19, NFR-06). (2) Continuous typing every 500 ms for 6 s: the deadline never exceeds first_unflushed + 5 s and at t0+5000 poll starts a job (NFR-05, inclusive). (3) An edit while the job is held at the gate returns without blocking (the reply is still absent when the call returns); after release one more flush writes the latest text and never more than one further job queues (FR-17, FR-18, EC-41). (4) flush_and_wait on a clean session returns Ok with no job and no file touched (EC-02). (5) Type a bare section break, flush, undo, redo: the redo bytes equal the persisted bytes (FR-22); EC-44: editing the same chapter before the reply arrives is not folded back, identity is assigned at the next flush, no orphan file. (6) Undo while a job holds the chapter: Ok in memory, state Dirty, the next flush writes the undone text (EC-42). (7) next_flush_deadline is None when Clean.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-24 — Failure handling without poisoning: outcomes, retry, reconcile, retry_recovery, close

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-20, TASK-22, TASK-23
**Spec refs**: FR-09, FR-24, FR-25, FR-26, FR-27, FR-28, NFR-04, EC-09, EC-28 to EC-40
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/reconcile.rs` (impl EditingSession block)
- `crates/stesura-core/src/editing_session/failure.rs` (impl EditingSession block)
- `crates/stesura-core/src/editing_session/flush_schedule.rs` (retry and suspension wiring only)
- `crates/stesura-core/src/editing_session/tests/failure.rs`
- `crates/stesura-core/src/editing_session/tests/reconcile.rs`
- `crates/stesura-core/src/editing_session/tests.rs` (rewrite the tests that pinned the poisoned flag and the silent boundary no-op)
- `crates/stesura-core/src/error.rs` (Rustdoc of ReopenRequired only)
**Agent**: rust-engineer
**Tech context**: recoverable flush failures, fault injection on the worker thread, reconcile, close semantics

**Description**:
Add the failure-side session API as `impl EditingSession` blocks in the owning modules: automatic retry once per 800 ms interval after NothingWritten, PartiallyPublished and RecoveryRequired (M5D-08); suspension after ExternalChange (an explicit `flush_and_wait` fails the same way until a choice is made); `reconcile(Reconcile) -> Result<Option<Reconciled>, StorageFailure>` (only in Failed(ExternalChange); clears the history on success; prose and history unchanged if reload or retention fails); `retry_recovery()`; `requires_reopen()` true only in Failed(Unrecoverable); `close(self) -> Result<(), Box<(Self, StorageFailure)>>` (close the group, flush and wait, stop and join the worker, drop the history; on failure hand the session back so no prose is dropped, M5D-18) and a `Drop` that waits for an in-flight job, never starts a write and never panics. Remove every use of the sticky flag; edits, Undo and Redo keep working in every Failed state (FR-24). Doc-only change on `Error::ReopenRequired`: the session no longer produces it (M5D-12). Rewrite the pinned tests (poisoned session, silent boundary no-op) in place by name; delete none (OQ-M5-12).

**Test to write first** (TDD):
```
Fault matrix with the worker hooks, each case repeated with an edit made while the flush is held at the gate (NFR-04: every typed word present in memory or on disk, zero losses): (1) External change gives Failed(ExternalChange), no file written, edits, undo and redo still accepted, no automatic retry over 10 intervals, an explicit flush_and_wait fails the same way (EC-28, EC-29). (2) A fault after staging gives RecoveryRequired{recovered:true}; the next poll after 800 ms writes the remaining difference and the state is Clean without reopening (EC-30, FR-28). (3) A fault after the first of two files gives PartiallyPublished{recovered:true} and both files hold the session text (EC-31). (4) KeptBoth replay gives ExternalChange with a retained copy (EC-32). (5) Manifest deleted gives Failed(Unrecoverable), requires_reopen true, manuscript() still holds every typed word, and only retry_recovery touches the disk (EC-33). (6) A store failing every write over 10 intervals gives at most 10 attempts with the same outcome and no panic (EC-34). (7) reconcile KeepMine and ReloadAndReapply per EC-38 and EC-39 with history cleared; reconcile outside ExternalChange gives Ok(None). (8) close on a clean empty session gives Ok without writing and the worker joined (EC-09); close with a failing store returns the session and the failure with the prose intact. (9) Drop with a job in flight does not panic and starts no write.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean

---

### TASK-25 — MC-03 measurement tests: recording latency, flush cost, history memory

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-11, TASK-12, TASK-21, TASK-23
**Spec refs**: FR-30, NFR-01, NFR-02, NFR-03, NFR-06, NFR-09
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `crates/stesura-core/src/editing_session/tests/measure.rs`
**Agent**: test-writer-fixer
**Tech context**: latency percentiles, /proc/self/statm resident-set delta, deterministic fixtures, allocation counting through Arc

**Description**:
Measurement tests on the shared fixtures of TASK-12. [ASSUMED] resolution of OQ-M5-24, a deviation from M5D-16 (section 6): they are ordinary tests, not `#[ignore]`, because the counted CI step requires ignored == 0. Their correctness assertions always run (counts, zero storage calls on the recording thread, history shares chapter allocations, a flush writes exactly one file). The timing and memory thresholds (p95 < 10 ms recording on the 150,000-word, 100-chapter book; p95 < 10 ms while an injected 500 ms write is in progress; resident growth with 50 groups on the 200,000-word fixture, provisional ceiling 64 MiB, budget fixed from the first measurement) apply only when `STESURA_MEASURE=1` in a release build with one test thread; the numbers are printed and recorded in TASK-27. No wall-clock assertion runs in CI. Also time `replace_projected` (full projection comparison, M5D-17) beside the position API and report it without optimising it.

**Test to write first** (TDD):
```
Always on: on the NFR-01 fixture, 1,000 typed edits spread over 100 chapters give zero storage calls on this thread, zero file writes and every edit Applied. In the gate-held 500 ms flush case every edit returns before the gate is released. One edit in one chapter then a flush writes exactly 1 chapter file (snapshot compare, NFR-06). 50 groups on the NFR-03 fixture hold at most one new chapter allocation per touched chapter per group (ptr_eq count). With STESURA_MEASURE=1 (release, --test-threads=1): p95 of 1,000 recorded edits < 10 ms; p95 during the held flush < 10 ms; the resident delta of 50 groups against an empty history is printed and compared with 64 MiB; a failure prints the percentile table.
```

**Acceptance criteria**:
- [ ] Test written first and observed failing (a compiling test that fails at run time, see rule 7)
- [ ] Implementation makes the test pass
- [ ] No regressions: `cargo test --locked -p stesura-core` passes and the core test count is not lower than before the task
- [ ] `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` clean
- [ ] The command used and the p50, p95, max and memory numbers are captured for TASK-27 (hardware, toolchain, commit)
- [ ] `cargo test --locked -p stesura-core --no-default-features` reports ignored 0

---

### TASK-26 — Raise the counted test floor and run every local gate

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-24, TASK-25
**Spec refs**: NFR-07, NFR-08, NFR-10, MC-01
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `.github/workflows/application.yml` (the numeric floor only)
- `tests/test_packaging.py` (CORE_TEST_FLOOR only)
**Agent**: infra-ops
**Tech context**: CI gates, the test-floor contract of tests/test_packaging.py, cargo tooling

**Description**:
Run the AGENTS.md section 5 gates available on the host from `/home/stesura-dev/stesura-m5` and record exact results: counted core tests (passed and ignored), the workspace with `--no-default-features` and `--all-features`, clippy, fmt, `python3 tests/test_packaging.py`, `test_features.py`, `test_catalogs.py`, the xvfb smoke with the golden diff and the keyboard smoke if the GTK build works on the host (otherwise record the observed limitation; CI is then the evidence). Then raise the floor from 690 to the measured passed count in both `application.yml` (`test "$passed" -ge N`) and `CORE_TEST_FLOOR` in `tests/test_packaging.py` (OQ-M5-33; raising only strengthens the gate). Verification checks: `cargo tree -p stesura-core` shows no gtk, gio or glib; `git diff main -- Cargo.lock` is empty (0 new packages, NFR-07); no verification call is removed (`git diff main -- crates` reviewed for deleted `verify` lines, NFR-10); aggregate cyclomatic complexity per source file below 500 where a tool exists, otherwise disclosed as unmeasured; every original test name is still present.

**Test to write first** (TDD):
```
Expectation first: `python3 tests/test_packaging.py` with CORE_TEST_FLOOR raised but application.yml not yet raised fails (red: floor mismatch message); once both are raised it passes. N equals the passed count printed by the counted command on this commit, and ignored is 0.
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed
- [ ] Every gate result recorded with its command and exit status; skipped gates named with the observed reason
- [ ] No gate, assertion, clippy rule or CI check weakened

---

### TASK-27 — M5 checkpoint in DEVELOPMENT.md with the MC-03 evidence

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-26
**Spec refs**: FR-30, NFR-03, MC-03
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `DEVELOPMENT.md` (append only, end of file)
**Agent**: rust-engineer
**Tech context**: project checkpoint prose with requirement IDs, measured evidence, remaining gaps

**Description**:
Append the M5 checkpoint after the last existing one, per AGENTS.md section 4 step 5: requirement IDs (FR-01 to FR-30), changes by module, assumptions (the [ASSUMED] OQ-M5-* actually used, including OQ-M5-24 and the placement deviations of section 6), the MC-03 numbers of TASK-25 with hardware, toolchain, build flags, fixture sizes, command and commit, the local gate results of TASK-26 (distinguishing implemented, locally observed and CI-verified), the new test floor, known gaps (OQ-M5-27; OQ-M5-28 forwarding of reports is Milestone 6; the GTK editor still not connected; MR-12 orphan section file), and the next step, Milestone 6. CI results are written only as "pending" until TASK-30 observes them. Earlier checkpoints are untouched.

**Test to write first** (TDD):
```
Check first: `git diff --numstat main -- DEVELOPMENT.md` shows 0 deletions. Red before: no M5 checkpoint heading in the appended region. Green after: the heading, a mention of FR-01 to FR-30, the p50 and p95 numbers, the hardware line, the floor value N of TASK-26 and the word "pending" for CI are present; no sentence claims a CI pass, UAT or release readiness.
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed

---

### TASK-28 — Push feature/m5-editing-session and open the draft pull request

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-27
**Spec refs**: AGENTS.md section 4 (owner-authorized push and draft PR only)
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `git remote state and the GitHub PR` (no file edits)
**Agent**: infra-ops
**Tech context**: git push, gh pr create --draft, guarded publishing

**Description**:
From `/home/stesura-dev/stesura-m5`: confirm the branch is `feature/m5-editing-session` and the working tree is clean (all task commits present, no secret or untracked build output); re-read the remote `main` head and reconcile if it moved (never force-push); `git push -u origin feature/m5-editing-session`; `gh pr create --draft --base main` with a title and body naming Milestone 5, the FR-01 to FR-30 status (implemented, locally observed, CI pending), the MC-03 numbers, the section 6 deviations, and the attribution line required by the session. Do NOT merge, do NOT mark ready for review, do NOT dispatch `flatpak.yml` or any workflow (not authorized).

**Test to write first** (TDD):
```
Commands first: `git status --porcelain` must be empty (red if not). After the push `git rev-parse HEAD` equals `git rev-parse origin/feature/m5-editing-session`. `gh pr view --json isDraft,baseRefName,headRefName` returns isDraft true, base main, head feature/m5-editing-session.
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed
- [ ] PR number, URL and head SHA recorded in the report
- [ ] No force push, no merge, no ready-for-review, no workflow dispatch

---

### TASK-29 — Push docs/m3-canon-decisions and open its draft pull request

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-13
**Spec refs**: FR-36, EC-50, OQ-M5-22
**Worktree**: DOCS — `/home/stesura-dev/stesura-m3docs` (branch `docs/m3-canon-decisions`)
**Files in scope**:
- `git remote state and the GitHub PR` (no file edits)
**Agent**: infra-ops
**Tech context**: git push, gh pr create --draft, scope check of a docs-only branch

**Description**:
From `/home/stesura-dev/stesura-m3docs`: verify `git diff --name-only main` lists exactly `docs/canon/ui-design-bible.md` and `DEVELOPMENT.md` (nothing under crates/, src/, tests/, .github/); push the branch; open a draft PR with base main whose body lists the three decisions, the Orca statement and the unperformed IBus and AT-SPI readback, and states that `application.yml` is path-filtered and did not run for these files (reported as not run, never as green). Add the required attribution line. Do NOT merge, mark ready, or dispatch any workflow.

**Test to write first** (TDD):
```
Commands first: `git diff --name-only main` must equal the two-file list (red if any other path). After the push `gh pr view --json isDraft,baseRefName` gives isDraft true and base main; `gh pr checks` output is recorded verbatim (expected: no application check, because the paths are filtered).
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed
- [ ] PR number, URL and head SHA recorded; "not run" stated for path-filtered workflows

---

### TASK-30 — Watch CI of the code pull request (single bounded foreground watch)

**Wave**: 11
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-28
**Spec refs**: AGENTS.md section 5 (exact-SHA CI evidence)
**Worktree**: CODE — `/home/stesura-dev/stesura-m5` (branch `feature/m5-editing-session`)
**Files in scope**:
- `none` (read-only observation of GitHub Actions)
**Agent**: infra-ops
**Tech context**: gh run list and gh run watch --exit-status, exact-SHA CI evidence

**Description**:
Find the run id of the Application workflow on the exact pushed SHA with `gh run list --branch feature/m5-editing-session --workflow application.yml -L 5` and confirm `headSha` equals the PR head; then ONE bounded foreground `gh run watch <run-id> --exit-status` (a failed, cancelled, timed-out or skipped run is not a pass; a path-filtered workflow that did not run is "not run"). If it is red, report the first reproducible failing job and its log lines to the orchestrator; do not push fixes from this task and do not poll in a loop. Never run `gh workflow run flatpak.yml` (not authorized). Report CI for the code PR and, for the docs PR, the observed checks as "not run (path filter)".

**Test to write first** (TDD):
```
Command-level: the exit status of `gh run watch --exit-status` is captured; the run's `headSha` equals `git rev-parse origin/feature/m5-editing-session`; the counted-test lines "stesura-core tests passed: N" and "ignored: 0" are read from the job log and quoted.
```

**Acceptance criteria**:
- [ ] Check(s) written first and observed failing (red) before the work starts
- [ ] Check(s) pass after the work
- [ ] No regressions and no out-of-scope file changed
- [ ] Result table: workflow, run URL, SHA, conclusion; failures quoted with the failing step name
- [ ] The CI "pending" line in DEVELOPMENT.md is NOT edited here; the orchestrator decides on a follow-up commit

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list.
7. Shared worktree: all CODE tasks of a wave build in one worktree and one Cargo target. A red test must compile and fail at run time (add the signature first, assert the behaviour second); it must never break the build for a parallel task. During a task run only that module's tests; the whole `cargo test --locked -p stesura-core`, clippy and fmt run at each wave gate. A task that finds it must edit a file outside its scope stops and logs a section 6 entry instead of editing it.
8. Each task states its worktree and runs there only. DOCS tasks never touch `crates/`, `src/`, `tests/` or `.github/`; CODE tasks never edit `docs/canon/ui-design-bible.md`.
9. Gates are never weakened (AGENTS.md section 2): no removed baseline verification (NFR-10), no `#[ignore]`, no lowered floor, no `allow` added to silence clippy, no new dependency (NFR-07, `Cargo.lock` unchanged).
10. Evidence discipline: distinguish authored, locally observed and CI-verified results; never write a red or green that was not observed. A workflow omitted by path filters is "not run", not green.
11. Publication limits: TASK-28 and TASK-29 push and open **draft** pull requests only. No task merges, marks a PR ready, force-pushes, pushes to main, or dispatches `flatpak.yml` or any workflow. TASK-30 uses one bounded foreground `gh run watch --exit-status`.
12. Capability code lives in the owning submodule (spec 4.1). Only TASK-02, TASK-05 and TASK-21 edit `editing_session.rs`; TASK-22 and TASK-23 must leave it untouched.

---

## 6. Plan Changes

<!-- Append-only log. -->

- 2026-12-23 | plan | added | OQ-M5-24 resolution [ASSUMED, sp-qa proposal]: MC-03 measurement tests (TASK-25) are ordinary tests with thresholds gated by STESURA_MEASURE=1, not `#[ignore]` tests as M5D-16 says, because application.yml requires ignored == 0; needs owner or architect confirmation | [LP-IMPACT] if the owner prefers a separate non-counted CI step
- 2026-12-23 | TASK-03, TASK-19 | changed | the production `assert_send` block is created early in `send_assertions.rs` (TASK-03) so the Send risk surfaces in Wave 1 without waiting for `flush_worker.rs`; TASK-19 moves it into `flush_worker.rs` per M5D-14 and deletes the file
- 2026-12-23 | TASK-06 | changed | the manual test clock lives in `clock.rs` under cfg(test) instead of `editing_session/tests.rs` (spec 5.1 test-only contract) so TASK-06 owns one disjoint file and `tests.rs` stays with TASK-21, TASK-22 and TASK-24
- 2026-12-23 | TASK-02 | added | empty module and test-file stubs for every new file of spec 4.1 are created in Wave 1 so later parallel tasks never edit `editing_session.rs` or `journal.rs` only to add a `mod` line
- 2026-12-23 | TASK-21, TASK-22, TASK-23 | changed | capability code is placed in the owning submodules as `impl EditingSession` blocks (interim flush_and_wait in `flush_worker.rs`, legacy execute moved to `structure.rs`) so TASK-22 and TASK-23 run in parallel without touching the facade; spec 4.1 describes the facade as composition only
- 2026-12-23 | TASK-04 | changed | scheduled in Wave 2 (after TASK-03) because both may edit `document/edit.rs`; not on the critical path
- 2026-12-23 | TASK-08 | changed | scheduled in Wave 3 (after TASK-05) because TASK-05 updates a test call site inside `text_save.rs` (line ~921) that TASK-08 also owns
- 2026-12-23 | TASK-29 | changed | the docs push and draft PR are placed in the final publish wave with TASK-28, as the owner asked for push and PR steps to be final tasks, although its dependencies (TASK-13) are met by Wave 3; the orchestrator may run it earlier without conflict
- 2026-12-23 | TASK-26 | added | raising CORE_TEST_FLOOR (690) in `tests/test_packaging.py` and `.github/workflows/application.yml` to the measured count (OQ-M5-33); touches CI files, raise-only
- 2026-12-23 | plan | note | no `general-purpose` agent is used; `ui-designer` is the nearest specialist for the canon and checkpoint docs (no technical-writer is deployed in this project), `infra-ops` for git, gh and CI tasks, `test-writer-fixer` only for the pure test tasks TASK-12 and TASK-25
