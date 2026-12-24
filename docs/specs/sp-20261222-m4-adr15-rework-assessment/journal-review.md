I did not write `/home/stesura-dev/stesura/docs/specs/sp-20261222-m4-adr15-rework-assessment/journal-review.md`. This role has no write access and returns reports inline, so please persist the text below. The review was static, on worktree `/home/stesura-dev/stesura-m4rework` at 467ab0a. I ran no builds or tests, and cyclomatic complexity is estimated from branch-keyword line counts.

# Journal module review (ADR-15 items 8, 9)

## Summary
The journal is the module closest to the approved ADR-15. Item 8 (one intent shape) and item 9 (keep both versions) are already largely implemented. The rework here is a re-target of file kinds plus a few recovery-semantics fixes. It is not a redesign.

- `record::Intent` is `{schema_version=2, id, operation, writes: Vec<FileWrite{file, before, after}>}`, with the manifest required last.
- `replay::apply` classifies every write as Applied, Pending or Diverged. If anything diverged, it applies nothing. It retains the intended bytes under `conflicts/<intent-uuid>/` with `record.toml`, never deleting them, and returns `KeptBoth`.
- `Error::Conflict` is already `ExternalChange`.

The real work is that the journal is coupled to the first-text sidecar model: `BookFile::Annotations`, `NotesIndex` and `DarlingsIndex`, the `markdown` mirror, and `parse_chapter` / `serialise_chapter`. Waves (a) and (b) must land before (c) compiles.

## Findings

### Critical (blocks the rework)
1. **`BookFile` (`storage/book_file.rs`, `Tagged` wire enum) names the first-text layout.**
   - Remove `Annotations`, `NotesIndex` and `DarlingsIndex`, and `is_sidecar()`.
   - Remove the `InvalidSidecar` mapping in `read_text`, and the "absent sidecar means `Ok(None)`" rule, which is now wrong. Per STO-11, an absent file must never be read as "no records".
   - Add `Section(Uuid)` for `sections/<uuid>.md` and `Loose(Uuid)` for `loose/<uuid>.md`.
   - `Note` and `Darling` are already present with a plain `Uuid`.
   - `Tagged` is the serialised form inside intents and `conflicts/*/record.toml`. Changing it breaks any existing development intent, which D-08 allows.
   - `relative_path()` and `read_text()` must create or tolerate the new `sections/`, `notes/`, `darlings/` and `loose/` directories.
2. **`text_save.rs` (506 lines) is mostly sidecar code that goes away.**
   - `sidecar_writes` (about lines 120–205) builds `annotations.toml` and the notes/darlings index files through `serialize_annotations`, `serialize_notes_index` and `serialize_darlings_index`. Replace it with per-item writes (note, Darling, section files with a `+++` TOML header via `toml_edit`).
   - The "body before index" ordering rule disappears.
   - The comment "Note and Darling body files of records dropped from `next` are left on disk" breaks the model. With no index, a dropped item that stays on disk reappears on reload. Deletes must become `after: None` writes.
   - `validate()` currently forbids any removal, with `_ => Err(CorruptJournal)`. It must allow item-file removal and creation (`before: None`), but still refuse chapter removal and manifest writes in `Text` and `Document` intents.
   - `Text` versus `Document` exists only as `sidecars_allowed`. Decide whether to keep both tags or collapse them.
3. **`journal.rs::state_after` rebuilds an `OpenedBook` that no longer fits.**
   - It maintains the legacy `markdown: Vec<String>` mirror. The comment names TASK-35 as the planned removal. It also calls `parse_chapter(entry.id, title, text)` and carries over `placeholders()`, `notes()` and `darlings()` from the old document unchanged.
   - After the rework, an intent that writes `Note`, `Section` or `Darling` files must update those records in the next state. Otherwise `OpenedBook` goes stale after split, merge or save.
   - `save_document` repeats the mirror update at lines 209–219. Remove the `markdown` mirror (wave a), and make `state_after` call the new document-model parse, ideally reusing one function with `save_document`.
   - Placeholders now live in chapter text (item 6), so `BookDocument::new(chapters, placeholders, notes, darlings)` changes shape.
4. **Recovery can fail instead of keeping both (item 9).**
   - `replay::read_destination` returns `Err(InvalidBook)` for a symlink or non-regular destination, or a symlinked parent. `recover_pending` then aborts and the intent stays pending forever. The book is blocked by `RecoveryRequired` and cannot be loaded.
   - `publish()` returns `Err(ExternalChange)` when a destination diverges between classification and publication. This happens after earlier writes may already be published. It leaves the intent in place, so the user gets an error instead of "kept both".
   - Fix: treat a non-regular or non-UTF-8 destination as `Diverged` during classification. In `apply`, convert a mid-publish divergence into the retention path. A second pass would classify the published writes as `Applied`, so reclassifying and retaining is straightforward. Add tests for both cases.

### Important
5. **Removals are not covered by retention.** `apply` retains only writes with `after: Some`. A removal conflict retains nothing, because its `after` is `None`. Retention never preserves the destination's own on-disk bytes, and item 9 allows that because "the core keeps every on-disk file". Still, state in the spec that a conflicted removal leaves the file in place and retains nothing. Test this for note and Darling delete intents, which become real once item files replace indexes. `RecoveryOutcome::KeptBoth { retained }` carries only a count. For the reconcile UI it should expose the intent id, and `retained_copies` and `read_retained` already provide that.
6. **`InvalidSidecar` is overloaded.** `retained.rs::read_record`, `retained_copies` and `read_retained` return `Error::InvalidSidecar` for damaged conflict records. With sidecars gone, the name is wrong. Add a dedicated error such as `InvalidConflictRecord`. `error.rs` also needs its `Display`, `kind()` string and test lists updated, plus the UI error text in `src/ui/error_text.rs`. `UnsupportedText` is also still in `error.rs` and is to be narrowed under item 10.
7. **`.deleted-<uuid>.toml` (deletion.rs) depends on the manifest schema.**
   - `DeletedChapter { chapter: Chapter, index }` embeds the manifest `Chapter` entry. The `chapter.file != chapter_file(chapter.id)` check in `restored_manifest` assumes the old manifest shape. If `book.toml` drops `file` or `kind`, this archive and both validators change.
   - The archive uses `deny_unknown_fields` and `toml::to_string_pretty`. Item 1 says every TOML document carries `schema_version = 2`, so the archive keeps its version but must not use strict-unknown parsing if it should tolerate unknown keys. The `toml_edit` move needs a decision on whether Stesura-owned machine records (the intent and `record.toml`) follow it.
   - `deny_unknown_fields` on `Intent`, `FileWrite` and `Record` conflicts with "unknown keys preserved". These are Stesura-private, transient files, so keeping them strict is defensible. Record that decision.
8. **Split and merge do not handle sections.**
   - `merge_change::build_split` and `build_merge` (lines 318–415) manipulate chapter text and the manifest. Under item 5, splitting inside a section must give the new chapter's first section a marker if one is required. Merging must reconcile the marker rules: a marker after the join, and a marker at the start of the retained chapter's body.
   - Section data files in `sections/` are keyed by UUID, so they do not move. A merge that leaves a duplicate marker must fall back to an unknown block, not a rewrite.
   - `validate_split` and `validate_merge` (lines 450–579, about 130 lines of text-shape checks) must be rewritten against the new codec.
9. **Stale scaffolding.**
   - `#[allow(dead_code)] // Wired ... by TASK-34` on `validate_delete` and `validate_restore` (deletion.rs lines 149 and 171) is wrong, since `validate_operation` calls both.
   - `fault.rs` has `#[allow(dead_code)]` with comments saying "later M4 tasks" on `FaultPoint` and `reach`.
   - Remove these. AGENTS.md section 2.3 forbids silencing diagnostics.

### Suggestions
10. **The journal and lock live in the synced book folder.** `.pending-save.toml`, `.write-lock` and `conflicts/` are inside `books/<uuid>/`. The ADR records "keep the recovery journal, the lock and caches outside the synced folder" as later work, not in this decision. Keep `JOURNAL_NAME`, `LOCK_NAME` and `CONFLICTS_DIR` as single constants, which they already are, so the later move is a one-place change. `has_pending_save` and `intent_path` reach the book directory separately from `lock_book`. Consider one `book_dir(id)` helper.
11. **Duplicated lookup in `journal.rs`.** The `ManifestSource` and `ChapterSource` construction is repeated in `split_chapter_as` and `merge_chapters`. Under AGENTS.md section 2.3, keep it local unless a third caller appears. `ChapterSplit::apply` and `ChapterMerge::revert` repeat the pattern `state_after` → `apply_intent` → assign. Three more call sites in `deletion.rs` and `storage.rs` follow the same sequence. Consider one `commit(opened, intent)`, but only if it does not hide the lock or the error routing.
12. **`library.rs`-style API sprawl.** The public contract of `split_chapter`, `merge_chapters`, `save_document` and `save_manuscript` duplicates `ChapterSplit` and `ChapterMerge`. This is not a rework blocker.

## What was done well
- The `apply_intent` flow is correct and easy to follow. It takes the lock, rejects a pending intent, verifies the baseline, validates, stages, replays, clears, then refreshes the baseline only after the clear. A failed run leaves the caller's state matching the disk.
- The `fault.rs` and `fault_matrix.rs` design is strong. Fault points follow every durable step, call sites keep the early return visible, and the matrix interrupts at every point, including during recovery and a second recovery.
- Retention is carefully built. Copies are no-clobber, an identical copy is reused so retention can be retried, and the record is written last, so a directory without a record is a retention still in progress and is skipped.

## Verdict
This is a static pre-implementation assessment, so there is no approve or reject verdict. Items 1–4 above are the blockers for wave (c).

## Spec Inputs

### Components and files affected
- `storage/book_file.rs`: add `Section` and `Loose`, remove the three sidecar variants and `is_sidecar`, update `Tagged`, `relative_path` and `read_text`. Wave (b) owns this, and the journal depends on it.
- `storage/journal.rs` (420 lines): `state_after`, `save_document`, `validate_operation` and the `markdown` mirror.
- `journal/text_save.rs`: rewrite `sidecar_writes`, `build_document_intent` and `validate` around item files.
- `journal/record.rs`: `OperationKind` and the `validate` rules. `Chapter(None)` stays refused. Add rules for item-file removal.
- `journal/replay.rs`: classify non-regular or non-UTF-8 destinations as Diverged, and keep both on a mid-publish divergence.
- `journal/retained.rs`: swap `InvalidSidecar` for a conflict-record error, and optionally expose the intent id in the outcome.
- `journal/deletion.rs`: the archive depends on the manifest `Chapter` shape. Remove the stale `allow(dead_code)`.
- `journal/merge_change.rs` and `journal/append.rs`: build and validate against the new codec and section markers. `append.rs` checks `serialise_chapter(parse_chapter(..)) == source`, which becomes the codec's round-trip identity.
- `journal/fault.rs`: remove the stale attributes. No change needed beyond that.
- `error.rs` and `src/ui/error_text.rs`: new error variants, and `UnsupportedText` narrowed.

### Patterns to follow
- Keep one intent shape and exactly one `apply_intent` entry that takes the lock.
- Typed `BookFile` only. Never build a path from a string.
- Re-validate an intent read from disk, because it is untrusted. Keep the exhaustive `match` on `OperationKind` with no wildcard.
- Every durable step is followed by a visible `fault::reach(...)?`, with no wrapper helper.
- Atomic writes through `prepared_file`, the no-clobber `persist_noclobber`, and `sync_directory` after each publish.
- Update `opened` only after the intent is cleared.

### Anti-patterns to avoid
- Treating an absent file as "no records" (STO-11).
- Leaving a dropped item file on disk.
- Silencing diagnostics with `allow(dead_code)`.
- Carrying the `markdown` mirror forward.
- Rewriting unknown nodes in a section split or merge.
- Aborting recovery with an `Err` where item 9 requires keep-both.

### Integration constraints (public surface and callers)
- `Library::{has_pending_save, recover_pending, retained_copies, read_retained, split_chapter, merge_chapters, save_document, save_manuscript, delete_chapter, restore_deleted_chapter}`.
- Types: `ChapterDeletion`, `ChapterMerge`, `ChapterSplit` (each with `prepare`, `apply`, `revert`), `RecoveryOutcome {NothingPending, Replayed, KeptBoth{retained}}`, `RetainedCopy`.
- Callers outside the journal: `storage.rs` (the `build_append_intent` and `state_after` import, `append_chapter`), `storage/metadata_change.rs` (calls `apply_intent`), `storage/structural_command.rs`, `storage/listing.rs` (`RecoveryRequired` and pending checks), `editing_session.rs`, and `acceptance.rs`.
- UI: `src/ui/library_view.rs` (lines 197 and 241), `library_text.rs::recovery_text` (an exhaustive match on `RecoveryOutcome`; adding a field or variant forces the gettext catalogs to change), and `ui/smoke/{recovery,failure,locale_check}.rs`. The golden smoke text is in `tests/golden/smoke-en.txt`.
- Contract constraints: `Baseline` records files by `BookFile`, so item files must be recorded when read. New files from sync must not read as an "external change" in the tolerant-load design. Keep `RecoveryOutcome` a typed outcome (item 10).

### Tech debt that blocks or complicates the rework
- The legacy `markdown` mirror (TASK-35) and the `state_after` carry-over of records.
- The `InvalidSidecar` overload.
- The strict-unknown (`deny_unknown_fields`) versus preserve-unknown policy for private records, which must be decided before the `toml_edit` move.
- The tangle between `deletion.rs` and the manifest `Chapter` entry shape.
- The recovery-abort paths in finding 4.
- Journal, lock and conflicts inside the synced folder, which is accepted for now.

### Test coverage baseline
- About 95 `#[test]` annotations in the journal area, counted before the retargeting.
- Counts by file: text_save 9, record 14, retained 11, replay 8, merge_change/tests 17, deletion/tests 17, engine_tests 9, tests 8, switchover 7, fault_matrix 5, lock 2, append 5.
- `fault_matrix.rs` (633 lines) runs the interrupted and diverged scenarios for every operation kind. This is the strongest asset and must be retargeted, not rewritten.
- Tests that reference sidecars must be retargeted:
  - `text_save.rs` tests at lines 423 and 487–490, and the "sidecars" validation tests.
  - `record.rs` line 304 (a `BookFile::Annotations` write).
  - `retained.rs` lines 359 and 567, and the `InvalidSidecar` tests at 510–542.
  - `fault_matrix.rs` scenes with sidecar-bearing documents.
  - `acceptance.rs`, which has 4 sidecar references.
- Missing tests:
  - Recovery with a symlinked, non-regular or non-UTF-8 destination.
  - Divergence found mid-publish, after some writes are already published.
  - Removal writes: conflicted note and Darling deletes.
  - Item-file creation and removal intents, and a split and merge that carry section markers.
  - A conflict directory that contains `sections/`, `loose/` and `notes/` paths.
  - The sync-conflict-copy interaction of the duplicate-identifier rule, which belongs to wave (a) or (b).
  - Pandoc conformance for item-file headers and bodies, which is a CI requirement.
- Complexity per file is estimated from branch-keyword line counts. The largest are `merge_change.rs` (about 45), `retained.rs` (43), `deletion.rs` (36) and `text_save.rs` (34), including their tests. All are far below the 500 limit, with no splitting needed. `retained.rs` (645) and `fault_matrix.rs` (633) are the longest files, mostly tests.

Report file path (not written): `/home/stesura-dev/stesura/docs/specs/sp-20261222-m4-adr15-rework-assessment/journal-review.md`

Proposed lesson for the caller to persist (workflow category, nice-to-know): when a pre-implementation assessment asks for the gap against a revised ADR, first check how much of the new design the existing code already satisfies. Here the journal already matched items 8 and 9, and the real gap was the file kinds and the recovery-abort paths. Writing "rewrite the journal" would have been wrong.