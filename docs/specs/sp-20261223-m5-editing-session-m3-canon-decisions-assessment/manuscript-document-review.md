# Review: manuscript.rs and document/ (offset, edit, model, book) for M5 (pre-implementation)

I did not write this report to the requested path. My role returns findings inline and does not write report files, so the caller needs to persist it to `/home/stesura-dev/stesura/docs/specs/sp-20261223-m5-editing-session-m3-canon-decisions-assessment/manuscript-document-review.md`.

This was a static review of `/home/stesura-dev/stesura-m5` at 54d21d3, with paths relative to `crates/stesura-core/src`. I ran no tests. I read `manuscript.rs` lines 1-262 and its boundary tests, `document.rs`, `offsets.rs` lines 1-270, and `edit.rs` lines 142-300. I did not read all of `model.rs`, `book.rs` or `section_identity.rs`, and I did not review `editing_session.rs`.

## Summary

The module is a solid base for M5. It is GTK-free, has clearly stated offset semantics, makes cross-chapter edits atomic, and shares chapters through `Arc` so an edit copies only the chapters it touches. Nothing in it produces a change report, an affected place, or a boundary policy. The main gaps for M5 are these:

- Cross-chapter `replace` is an explicitly interim policy.
- Backspace or Delete across the virtual newline is a silent no-op.
- Each edit costs O(chapter) to O(book).
- No edit API returns a delta.

## Existing architecture and patterns

- **Offsets.**
  - Offsets are Unicode scalar values into a chapter's visible text. Blocks and stanza lines are joined by `\n`.
  - Section markers and line endings add nothing. Placeholders, anchors, section breaks and unknown blocks add one U+FFFC each.
  - The contract is documented in `document.rs` (lines 3-17) and is consistent with `offsets.rs` and `edit.rs`.
  - `Manuscript::project()` (lines 131-150) adds one virtual `\n` between chapters. It records spans per chapter, including empty chapters, which have the unique position `(id, 0)`.
- **Positions.**
  - `Position{chapter: Uuid, offset}` is stable under reordering.
  - The `OffsetIndex` and `Locus` types (`offsets.rs`) give node-identity coordinates, with prefix sums and a documented tie-break (a boundary belongs to the earlier leaf; the newline belongs to its block).
- **Edits.**
  - `ChapterDocument::replace(range, &str) -> Result<usize>` returns the caret and changes nothing on error.
  - `ChapterDocument::split(offset) -> (Body, Body)` and `Body::merged` are the structural primitives.
  - `ProtectedContent` and `UnsupportedText` give typed refusals.
- **Atomicity.**
  - `Manuscript::replace` clones the `Vec<Arc<_>>`, mutates the copy with `Arc::make_mut`, and swaps it in only on success (lines 195-212).
  - `changed_chapters` compares by `Arc::ptr_eq` (lines 224-241). It feeds `storage/journal/text_save.rs::save_manuscript`.
- **Documentation.** Rustdoc with `# Errors` sections is thorough and follows AGENTS.md. The document tests are strong (`edit.rs` 41, `offsets.rs` 15, `manuscript.rs` 11, `model.rs` 22, `book.rs` 21).

## Findings

### Critical for M5 (spec gaps, not defects in the shipped code)

1. **Backspace and Delete at a chapter boundary silently do nothing.**
   - Location: `manuscript.rs:172-213`; test at `:505-519`.
   - A range from `(ch1, len)` to `(ch2, 0)` builds three edits that are all empty, so every edit is skipped by `if range.is_empty() && text.is_empty() { continue; }`. The call returns `Ok(start)`.
   - The test `an_edit_across_the_virtual_newline_cannot_remove_it` asserts this no-op. The session cannot tell "refused" from "applied nothing" from the return value, so it would record an empty history action.
   - Fix: M5 needs an explicit OQ-01 outcome type, for example `enum BoundaryOutcome { Applied(..), Merge(ChapterId, ChapterId) /* structural command */, Refused(Reason) }`. Route Backspace or Delete that would cross a boundary to the structural `merge` command instead of `Manuscript::replace`. That decision belongs in the session or caller layer. Keep the manuscript-level no-op, but make the no-op detectable, for example by returning `Result<Option<Edit>>`.

2. **Cross-chapter selection replacement is documented as an interim policy and needs the OQ-02 decision.**
   - Location: `manuscript.rs:155-171, 180-193`.
   - The current behaviour keeps the tail of the first chapter and inserts the replacement there. It empties the middle chapters, keeping their IDs, and drops the head of the last chapter. It never merges or deletes chapters.
   - Chapters are only emptied, never merged or deleted, and the last chapter is not joined onto the first. Undo and Redo of such an edit therefore need only text snapshots, but the user-visible result (empty chapters left behind) may not match OQ-02.
   - If a middle chapter contains an unknown block or inline, the whole edit fails with `ProtectedContent`. A selection across three chapters can therefore be refused for a reason the user cannot see.
   - Fix: once the OQ-02 decision is made, either keep this policy and document it as final, or compose the edit as a `CompositeAction`. A composite action is a text replace followed by structural merges or deletes, reversible as one history entry (FR-13). Remove the "interim" wording from the docs either way.

3. **No edit API returns a delta, so a change report cannot be built from it.**
   - `Manuscript::replace` returns only a `Position`. `ChapterDocument::replace` returns only the caret offset.
   - A change report for views (FR-13: caret and affected place on Undo and Redo) needs, per touched chapter: `{chapter, old_range, new_len}`, or a flag for "emptied". It also needs, for the whole edit: the first and last chapter, and the post-edit caret.
   - `changed_chapters` is chapter-granular and only usable after the fact, against a baseline.
   - Fix: add one result type, for example `struct ChapterEdit { chapter: Uuid, removed: Range<usize>, inserted: usize }` and `struct EditOutcome { caret: Position, edits: Vec<ChapterEdit> }`. `Manuscript::replace` already holds this data in its local `edits` vector. The "affected place" for Undo is then the `ChapterEdit` of the inverse action.

### Important

4. **Per-keystroke cost is O(chapter) to O(book), which affects the NFR-01/02 latency measurement (MC-03).**
   - `Manuscript::resolve` (lines 245-256) calls `body().offsets()` to get a length only. Every call builds the full leaf index, including a `Vec<usize>` path clone per leaf, and `replace` calls it twice, plus `offsets().len()` for each middle chapter.
   - `ChapterDocument::replace` (`edit.rs:176-226`) runs `locate_block` linearly. It does `blocks[..first].to_vec()` and `blocks[last+1..]` as a deep clone of the whole chapter. It then runs `Body::new`, which revalidates identifiers, and rebuilds the `ChapterDocument`. A single keystroke deep-clones every block of the chapter.
   - `project()` rebuilds the whole book's text on each call. The tests call it repeatedly, and a session that re-projects after every edit is O(book).
   - Fix, in order:
     - Add a `Body::visible_len()` (a sum of `block_len`) and use it in `resolve`.
     - Make the prefix and suffix blocks `Arc`-shared, or edit in place on a single-block range (the 99% typing case).
     - Do not call `project()` on the recording path. Hold a cached `Projection` and update it from the `EditOutcome` delta.
   - Measure first on the NFR fixtures. I have not measured anything.

5. **`Manuscript::new` and `from_book` are the only constructors, and both require at least one chapter.**
   - After a delete or merge, the structural command must keep "never empty". Check that the session handles removing the last remaining chapter.

6. **`Projection::position` is ambiguous at no point, but its meaning for a caret at chapter end versus the next chapter's start deserves a stated rule.** Offset `end_of_ch1` maps to `(ch1, len)` and `end+1` to `(ch2, 0)`, which is unique because of the newline. A caret placed by Undo must choose between these two when a chapter was merged. State the rule (earlier chapter wins at its end, per `offsets.rs` `locate`).

7. **`Body::merged` can panic.** `edit.rs:264-275` uses `.expect(...)` when two bodies share an anchor or placeholder ID. Its doc-comment says chapters of one book never do. It also drops the first-section marker of the right body ("MR-20 later step"). Merge is exactly what OQ-01 Backspace needs. Using it in the session means either converting the panic into a `Result` or guarding with the book's `new` check, and deciding what happens to the right chapter's section marker (data loss otherwise).

8. **`ChapterDocument::replace` rebuilds with `ChapterDocument::new(self.id(), title.map(str::to_owned), body)`.** It copies the title on every edit. This is minor in cost, but the title and metadata flow through every edit, so the session must not rely on `replace` for title changes.

### Suggestion

9. `Manuscript::replace` is about 40 lines and mixes resolution, edit planning and application (clean-code targets 20 lines). Splitting it into `plan_edits` and `apply` is the natural place to produce the `EditOutcome` from item 3. The `Vec<(usize, Range<usize>, &str)>` tuple should become a named struct.
10. `Position` and `Span` have no `#[must_use]`, and `Span` and `Projection` have no rustdoc on fields beyond a one-line comment.
11. `document.rs` carries an `#[allow(unused_imports)]` with a "later M4 task" comment, and the `pub(crate)` exports are "pending". M5 will need `BookDocument` and `ChapterDocument` visible to the session, so decide the public surface rather than widening it ad hoc.
12. `docs` still say "interim policy" in the module header (`manuscript.rs:11-13`). Update them in the same commit that settles OQ-02.

## What was done well

- The offset contract is written once (`document.rs`) and each rule is pinned by a test. Examples are `ranges_count_unicode_scalars_not_graphemes`, `projection_maps_all_unicode_offsets_including_empty_chapters`, and `markers_take_no_offset_and_survive_edits`.
- Atomic edits plus pointer-identity change detection (`make_mut_copies_only_the_edited_chapters_and_leaves_the_baseline_intact`) already match what a debounced off-thread flush needs. The save path takes only chapters whose `Arc` differs.
- Refusals are typed (`ProtectedContent`, `UnsupportedText`, `InvalidLocation`) and the docs enumerate them, so the session can map each to a distinct user-visible reason.

## Spec Inputs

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