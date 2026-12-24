I could not save the report to `docs/specs/sp-20261222-m4-adr15-rework-assessment/session-core-review.md`. This role has no write access, so the full report is below for you to save. Nothing was modified, and I ran no tests, builds or lint. All findings come from static reading of the worktree at `/home/stesura-dev/stesura-m4rework`, commit 467ab0a.

# Session-core review: pre-implementation assessment for the ADR-15 rework

Scope: `crates/stesura-core/src/` — `editing_session.rs`, `editing_session/projected_group.rs`, `manuscript.rs`, `error.rs`, `testing.rs`, `lib.rs`, `features.rs`. I also read the callers of the storage, codec and journal APIs.

## Summary

This module set is small and well isolated. The production code of `editing_session.rs` is about 278 lines (the file is 1433 with tests), `manuscript.rs` is about 258 (560), and `error.rs` is 256. The module is coupled to the codec and storage layers through a handful of calls, listed under Integration points. The ADR-15 rework therefore touches it in four places:

- `error.rs`.
- `testing.rs`.
- The history model, which is the one real design gap (finding C-1).
- A few doc and test strings.

`features.rs` and `lib.rs` are unaffected apart from the doc comment.

## Item 10 is largely already done

The first M4 text already landed most of ADR-15 item 10. The rework must not redo it, and the wave plan should say so. What I found in the code:

- `Error::ExternalChange` exists, and there is no `Error::Conflict`.
- `Library::list()` returns `LibraryListing { books, damaged }` (`storage/listing.rs`).
- `recover_pending` returns `RecoveryOutcome { NothingPending, Replayed, KeptBoth { retained } }` (`storage/journal/replay.rs`).
- `UnsupportedText` is already narrowed to reserved characters: CR, NUL and U+FFFC.
- `ChapterText`, `markdown::encode` and `markdown::decode` are gone. `markdown.rs` exports only `parse_body`, `parse_chapter`, `serialise_body`, `serialise_chapter` and the crate-private `canonical_block`.
- `SCHEMA_VERSION` is already 2 in `storage/manifest.rs`.
- A `conflicts/` area and `RetainedCopy` already exist (`storage/journal/retained.rs`).

Still open from item 10:

- The sidecar index types (`storage/sidecar.rs`: `PlaceholderEntry`, `NoteEntry`, `DarlingEntry`, `*_index` parse and serialise) are not yet replaced by item files.
- `PlaceholderRecord` is not yet moved into the document model.

## Gap: current code against ADR-15 items 1-10

The gaps below are in or touching my module set. Gaps in other modules are one line each.

### Items 1 and 7: `toml_edit`, item files, schema_version 2 everywhere

- `toml_edit` is not a direct dependency. `crates/stesura-core/Cargo.toml` has only `serde`, `toml`, `uuid` and `tempfile`.
- `Cargo.lock` already carries `toml_edit` 0.22.27 and 0.25.21, so adding it is cheap. It still needs `cargo deny` and `flatpak/prepare.sh` vendoring checks.
- Strict unknown-key refusal exists in three places, and all three must change together with the `toml_edit` move:
  - `#[serde(deny_unknown_fields)]` on `manifest.rs:34`.
  - Eight uses in `sidecar.rs`.
  - The journal record in `journal/record.rs`.
- `BookFile` (`storage/book_file.rs`) has `Annotations`, `NotesIndex` and `DarlingsIndex`, and `record.rs` mirrors them in its wire enum. Item 7 removes the three index kinds. It adds `Section(Uuid)` and `Loose(Uuid)`, and keeps `Note` and `Darling`.
- `DeletedChapter` stays.
- Wave (b) scope for this module: none directly. Wave (b) is the storage layout work.

### Items 2, 3 and 5: dialect, canonical-or-unknown, sections

- The model has `Block::SceneBreak(SceneId)`. The identity sits on the break, which is exactly what ADR-15 rejects.
- ADR-15 item 5 puts identity in a `[]{#s-<uuid>}` marker paragraph at the start of a section. The first section has a marker and no `***`. A model change is needed in `document/model.rs`: a section-marker block or a `SectionId` field on the block sequence, plus a bare `SceneBreak` without an identifier.
- `Mark` has no Bold, and the `Inline::Marked` validation (`validate_marked`, "ambiguous shapes") assumes the old mark set. Bold and `***x***` must be added there, in `document/model.rs` and in the codec under `markdown/`.
- Offsets, per `document.rs` `//!`: markers contribute nothing. A break is still one U+FFFC, and Placeholder and Anchor are one U+FFFC each. `Manuscript::project()` uses `body().visible_text()`, so it needs no change if `offsets.rs` is updated correctly. The `document.rs` `//!` text mentions `SceneBreak` and `Marked adds nothing` and must be updated.
- The duplicate-identifier rule contradicts the current model:
  - `Body::new` calls `check_identifiers_unique` (`model.rs:341`) and fails with `DuplicateIdentifier`.
  - `BookDocument::new` and `assemble` (`book.rs`) also fail on duplicates, or demote them with `demote_body`.
  - ADR-15 item 5 says both boundaries stay, the first keeps the identifier, and the other gets a new one at the first edit with a notice.
  - Loading must therefore tolerate a duplicate section identifier. Section ids need to leave the strict uniqueness set, or the check needs a "tolerate on load" mode. Anchor and placeholder duplicates are not covered by the ADR and should stay strict or be decided explicitly.
- Item 5 says section identifiers are assigned for bare `***` sections "at the next edit of that chapter, never on opening". This is an edit-time side effect. It must be in the same journaled write as the text edit, and it affects `EditingSession` (finding C-1).

### Item 6: placeholder text inline, no `annotations.toml`

- `PlaceholderRecord { id, text, resolved }` lives in `document/records.rs`, and the docs describe `annotations.toml`.
- In ADR-15 the reminder text is in the chapter span. The `resolved` flag disappears, because resolving removes the span (undoable).
- `Inline::Placeholder(PlaceholderId)` must become a placeholder with text, with the text excluded from visible text and still one U+FFFC. `BookDocument.placeholders` and `set_placeholders` go away.

### Item 4: offsets

- No change for the editing session. The U+FFFC-per-atom rule is already how `Manuscript::resolve` and `replace` work.

### Item 8: one intent shape

- `OperationKind` has eight variants: Text, Document, Append, Split, Merge, Delete, Restore, Metadata. ADR-15 calls for one "operation tag plus ordered file writes, manifest last". That is a journal wave (c) concern.
- For the session, the only requirement is that `StructuralCommand::apply` and `revert` keep their signatures.

### Item 9: keep-both

- `RecoveryOutcome::KeptBoth` already exists. The retained-copy record reuses `Error::InvalidSidecar`, which is a misnomer once sidecars are gone (see I-3).

## Findings

### Critical

- **C-1. History cannot undo section and record side effects.**
  - Where: `editing_session.rs:15-47`, `:184-196`; `manuscript.rs:83-86`.
  - `Action::Text` holds `before` and `after` as `Manuscript` values. A `Manuscript` is only `Vec<Arc<ChapterDocument>>`.
  - The ADR-15 edit semantics create effects outside chapter bodies:
    - Assigning a section identifier at the first edit.
    - Duplicate-id repair that copies section data.
    - Orphaned `sections/` files when a break is removed.
    - Placeholder and anchor removal affecting `notes/` targets.
  - `persist_text` calls `Library::save_manuscript`, which writes only the chapters found by pointer comparison (`storage/journal/text_save.rs:37`). The item-file writes live in a different path, `save_document` and `sidecar_writes`.
  - Consequence: Undo and Redo would restore chapter text but not the section files or records written by the same action. Undo would leave an orphaned or mismatched item file, and the document the session holds could diverge from disk.
  - Fix: make the history unit a document snapshot instead of a `Manuscript`. For example `Action::Text { before: Arc<BookDocument>, after: Arc<BookDocument> }` persisted through `save_document`, or a `Manuscript` extended to carry the section and record maps. Chapters are already shared by `Arc`, so a snapshot of `Arc` handles is cheap. Decide this in the spec before wave (a), because it fixes the API of `Manuscript`.

### Important

- **I-1. `Manuscript::replace` has no policy for section data when a selection spans breaks.**
  - Where: `manuscript.rs:172-222`.
  - A cross-chapter selection empties middle chapters with `0..len`. Per item 5, "section data whose marker is missing is kept and listed, never deleted". Today nothing even knows about section markers.
  - Needed: a rule in `ChapterDocument::replace` (`document/edit.rs`) for deleting a break or a marker. Either the marker is protected content, or the section is merged and the orphan is reported.
  - Test it by property tests in the style of `markdown/properties.rs`.

- **I-2. `ProjectedEdit` and `replace` are text-only.**
  - Where: `editing_session.rs:87-165`, `projected_group.rs:9-18`.
  - ADR-15 needs undoable non-text edits: resolve placeholder (remove the span), edit a placeholder reminder (rewrites the chapter), and later add or remove a note anchor. Today the session has no entry point for them.
  - Suggest one new `EditingSession` method per operation, or a `DocumentEdit` enum next to `StructuralCommand`.
  - If these edits belong to later milestones, say so in the spec and keep the history unit in C-1 general enough.

- **I-3. `error.rs` carries stale or wrong variants and text.**
  - `InvalidBook` doc says "unreadable as a v1 book", and its Display text is "not a readable version 1 book" (`:57`, `:101`). ADR-15 item 1 says there is no version 1 handling.
  - `InvalidSidecar` ("sidecar file") is reused by `journal/retained.rs:196-294` for the conflicts record. It is a misnomer once sidecars are gone.
  - There is no channel for "unknown keys preserved and reported" or "duplicate identifier fixed, with a notice". `Error` must stay fieldless and path-free (tests `other_errors_have_a_message_without_paths_and_no_source` and `new_variants_are_fieldless_and_path_free`), so notices need their own type, for example a `Notice` or `LoadReport` on `OpenedBook` or in the listing. Do not add an `Error::Notice`.
  - Suggested changes: rename `InvalidSidecar` to `InvalidItemFile` (or split it), fix the `InvalidBook` text, and decide whether `UnsupportedVersion` covers both `book.toml` and item headers.
  - Every rename touches the `kind()` map and message tests in `error.rs`, and `src/ui/error_text.rs:20-73`.
  - A changed msgid also needs `sh po/update-pot.sh` and `tests/test_catalogs.py`.

- **I-4. `OpenedBook.markdown: Vec<String>` is a transitional mirror and the legacy plain-prose API is still live.**
  - Where: `storage.rs:44-112`.
  - `chapter_prose` re-parses with `parse_body` on every call, and `is_plain_prose` is the gate. With section markers a chapter with a marker is no longer "plain prose", so `prose()` and `chapter_prose()` will return `ProtectedContent` for a chapter the UI still treats as one buffer.
  - The same legacy API is what the editing-session tests use to build fixtures: `Library::save_chapter` and `append_chapter` in `book_with`, and `chapter_prose` in `prose()`.
  - The GTK editor uses `Library::save` and `prose()`. The brief says "adapt at call sites only", so check that a sole section without a referenced marker stays plain prose. By item 5 it does, because a marker is written for a sole section only when referenced.
  - Recommend retiring the `markdown` mirror before or in wave (a), since the rework changes what "plain prose" means.

- **I-5. `testing.rs` `HOSTILE_ALPHABET` lacks characters the new dialect makes significant.**
  - It has `\\ * _ [ ] ~ | # < > \``, but not `{` and `}` (spans, markers, anchors, placeholders), `+` (the `+++` header fence), or a digit-dot sequence for list starts.
  - Add `{`, `}`, `+`, `.` and `-`. The test `alphabet_has_at_least_20_distinct_chars_and_required_members` needs its required-members list updated.
  - Property and golden tests (`markdown/properties.rs`, `markdown/inline.rs:537`) depend on it. Larger alphabets increase `all_strings` enumeration cost (n^k), so re-check `max_len` in the callers.

### Suggestions

- **S-1.** `Manuscript::replace` builds `edits: Vec<(usize, Range<usize>, &str)>` as an anonymous tuple, and the function is about 50 lines (limit about 20). Name the tuple as a small struct when touching it for I-1. Do not extract helpers that merely hide the Arc copy-on-write (AGENTS.md 2.3).
- **S-2.** `editing_session.rs:87-134`: `replace` and `replace_projected` both call `Manuscript::from_book` and recompute `project()` for the staleness check. With a document snapshot (C-1) the check could compare `Arc::ptr_eq`. Do not do this unless measured.
- **S-3.** Add `#[must_use]` and `# Errors` consistently to `Manuscript::chapters` (done) and to `ProjectedGroup::preview` (missing `# Errors` is fine there, but `into_candidate` has no Rustdoc).

## Integration points: public API that other modules depend on

| Item | Callers |
|---|---|
| `EditingSession::{open, book, replace, replace_projected, replace_projected_batch, begin_projected_group, commit_projected_group, execute, undo, redo, can_undo, can_redo, requires_reopen}` | `src/ui/smoke/projected_group.rs` only. The live editor does not use it (CLAUDE.md). |
| `ProjectedEdit`, `ProjectedGroup` | `src/ui/projected_action.rs`, `src/ui/smoke/projected_group.rs` |
| `Manuscript::{from_book, new, chapters, project, replace, changed_chapters}`, `Projection`, `Position`, `Span` | `storage/journal/text_save.rs:37` (`save_manuscript`), `storage/journal/{tests,switchover_tests,fault_matrix}.rs`, `smoke/projected_group.rs` |
| `Error` (all 21 variants, exhaustive) | `src/ui/error_text.rs` matches all of them, so any variant change breaks it at compile time (by design). `library_text.rs`, `smoke/locale_check.rs` and `failure.rs` use `RecoveryOutcome` and `DamageReason`. |
| `OpenedBook.manifest`, `.document()`, `.prose()`, `.chapter_prose()` | `editing_session.rs`, `manuscript.rs`, `src/ui/editor_view.rs` |
| `StructuralCommand::{apply, revert}` (`pub(crate)`) | `editing_session.rs` `Action` |
| `ChapterDocument::{id, title, body}`, `Body::{visible_text, offsets}` (`crate::document::model`, crate-private module) | `manuscript.rs` |

`document` is private in `lib.rs`. The `Manuscript::new(Vec<ChapterDocument>)` signature exposes a crate-private type in a public API. It compiles only because `ChapterDocument` is `pub` inside a private module. Decide whether to export `document` publicly at the wave (a) boundary.

## Tech debt that blocks or complicates the rework

1. **The `OpenedBook.markdown` mirror and the legacy mutators** (I-4). Remove them first, or at least pin their behaviour, because the rework redefines plain prose.
2. **Session history built on `Manuscript` only** (C-1). Settle the history unit before touching `manuscript.rs`, or wave (a) and wave (c) will both have to redo it.
3. **Strict-parse and `toml_edit` migration is coupled.** The unknown-key check is removed "only together with" the `toml_edit` move (ADR item 1). Do manifest, item-file headers and journal record in one wave (b) commit sequence. Do not leave a mixed state.
4. **The first-text vocabulary is spread across docs.** `document.rs` `//!`, `records.rs` header (mentions `annotations.toml`), `book.rs` header, `sidecar.rs` header, and the `Error` docs all describe the first text. AGENTS.md 2.1 requires updating them in the same commit.
5. **Test infrastructure for Pandoc.** `container/Containerfile` already installs Pandoc 3.15, but `.github/workflows/application.yml` does not mention Pandoc or a container image. A conformance test that shells out to `pandoc` needs a CI step (install, or run in the image), or it will fail or silently skip. Decide skip-vs-fail when the binary is missing. Do not let it skip silently in CI. `cargo test` also needs the binary on the Flatpak builder, which is offline.
6. **`library_state.rs` and `features.rs`** use `toml` and a separate `library.toml`. ADR item 1 applies to "every TOML document of a book", so `library.toml` is outside it. Say so explicitly in the spec so nobody migrates it by accident.

## Test coverage baseline

- 431 `#[test]` functions in `stesura-core`. In this module set: `editing_session.rs` 30, `manuscript.rs` 11, `error.rs` 6, `testing.rs` 6, `features.rs` 9.
- I did not run them, so I cannot say which pass.

The `editing_session.rs` tests are almost all behavioural: history, projected groups, fault injection through the `Write` enum, and `ExternalChange`. They do not depend on the on-disk item layout, except for the path `books/{id}/manuscript/{first}.md` (unchanged by ADR-15) and the `snapshot()` helper, which walks `books/` and is layout-agnostic.

Tests that need retargeting:

- **`error.rs`:** the list in `other_errors_have_a_message…`, the exhaustive `kind()` map, and any renamed variant or message (`InvalidBook`, `InvalidSidecar`).
- **`src/ui/error_text.rs` tests:** the variant lists at lines 58 and 69.
- **`manuscript.rs` tests:** `storage_projection_round_trip_keeps_titles_and_source_separate` (`:391`), and the tests using `parse_chapter` fixtures that contain scene breaks or marks.
- **`editing_session.rs` `book_with`** (`:877`): uses the legacy `save_chapter` and `append_chapter`. Retarget it if I-4 removes them.
- **Outside this module:** sidecar, journal and acceptance tests that reference `BookFile::Annotations`, `NotesIndex` and `DarlingsIndex`, for example `journal/text_save.rs:412-423` and `journal/record.rs:304`.

Coverage gaps the rework must add:

- Undo and Redo of an edit that assigns section identifiers (C-1).
- Selection across a break and a marker (I-1).
- A duplicate section identifier loaded and then repaired at the first edit.
- Placeholder edit and removal through the session (if in scope, I-2).
- A Pandoc conformance test over every sample in `docs/FILE-FORMAT.md` and ADR-15.
- Bold, `***x***` and unknown-attribute span round trips in the property tests.

## Complexity risk (AGENTS.md: 500 per file)

- In this module set, no file is near 500. Lines containing branching tokens: `editing_session.rs` 40, `manuscript.rs` 21, `features.rs` 24, `error.rs` 13, `testing.rs` 11. That is a rough count of lines, not cyclomatic complexity, and I measured with no tool.
- Risk lies outside the module set:
  - `storage.rs` (1333 lines).
  - `document/edit.rs` (955), which the section and bold work will grow.
  - `markdown/properties.rs` (808).
  - `storage/library_state.rs` (727).
  - `document/book.rs` (723).
  - `journal/retained.rs` (645) and `journal/fault_matrix.rs` (633).
- Measure these with a tool before wave (a) and (c), and do not claim compliance without a measurement.

## What was done well

- `EditingSession` keeps a strict write-then-record order, and its `failed` flag turns every later call into `ReopenRequired`. The fault-injection test `a_failed_write_is_typed_and_requires_reopen` covers it through all four write kinds.
- `Manuscript` shares chapters by `Arc`, so cloning for undo is cheap. `replace` works on a copy of the handle list, so a refused edit leaves `self` untouched, and `changed_chapters` compares by pointer.
- `Error` is fieldless and path-free, with an exhaustive `kind()` test and exhaustive UI matching. This gives compile-time pressure to word every new variant, which is a good fit for the rework.

## Verdict

APPROVE WITH NOTES for starting the rework. C-1 is the one item to settle in the spec before wave (a) begins. C-1 is a design gap in the current structure that the approved ADR makes load-bearing, not a defect in shipped behaviour.

## Spec Inputs

**Components and files affected**
- `crates/stesura-core/src/error.rs`: rename or split `InvalidSidecar`, fix `InvalidBook` text and docs, decide `UnsupportedVersion` scope, add no data to `Error`.
- `crates/stesura-core/src/manuscript.rs`: rule for section markers and breaks in `replace` (I-1), possibly carry section and record state (C-1).
- `crates/stesura-core/src/editing_session.rs`: history unit, `persist_text` write path, possibly new non-text edit entry points.
- `crates/stesura-core/src/editing_session/projected_group.rs`: only if the history unit changes.
- `crates/stesura-core/src/testing.rs`: extend `HOSTILE_ALPHABET` with `{`, `}`, `+`, `.`, `-` and update its required-members test.
- `crates/stesura-core/src/lib.rs` and `document.rs` docs, `features.rs`, `library_state.rs`: no code change. Update the crate doc.
- Dependent files, owned by other waves: `document/{model,book,edit,offsets,records}.rs`, `markdown/*`, `storage/{manifest,book_file,sidecar,library_state}.rs`, `storage/journal/*`, `src/ui/error_text.rs`, `po/*.pot`, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `flatpak/prepare.sh`, `.github/workflows/application.yml`.

**Patterns to follow**
- Fieldless, path-free `Error`, with exhaustive matches in tests and UI.
- `Arc<ChapterDocument>` copy-on-write and pointer-based change detection.
- Validate fully in memory, then do one journaled write, then record history.
- Typed outcomes (`RecoveryOutcome`, `LibraryListing`) instead of overloaded errors.
- Each public fallible item has `# Errors`. Update docs in the same commit as the code (AGENTS.md 2.1).

**Anti-patterns to avoid**
- Keeping the first-text vocabulary (`SceneBreak(SceneId)`, `annotations.toml`, `resolved`).
- Adding an `Error` variant that carries a notice or a path.
- A helper that hides the copy-on-write or the lock (AGENTS.md 2.3).
- Doing the `toml_edit` move and the strict-check removal in separate states.
- A conformance test that skips silently when `pandoc` is missing.
- Migrating `library.toml` by accident.

**Integration constraints**
- `Library::save_manuscript` and `StructuralCommand::{apply, revert}` signatures, the `OpenedBook` fields (`manifest`, `document()`, `prose()`, `chapter_prose()`), the `Error` variant set (UI matches all of it), `RecoveryOutcome` and `LibraryListing`, `ChapterDocument` and `Body::{visible_text, offsets}`.
- The live GTK editor uses only `Library::{load, save, list, recover_pending}` and `OpenedBook::prose()`. `EditingSession` is reached only from the smoke test.

**Tech debt that blocks or complicates the rework**
- The `OpenedBook.markdown` mirror and the legacy plain-prose API (I-4).
- The `Manuscript`-only history unit (C-1).
- The coupled strict-key and `toml_edit` change.
- First-text docs in many headers.
- No Pandoc step in `application.yml`.
- The private `document` module behind a public `Manuscript::new`.

**Test coverage baseline**
- 431 tests in `stesura-core`, not executed here. The session tests are layout-agnostic.
- Retarget the lists in `error.rs` and `error_text.rs` and the fixtures in `book_with`.
- Add the Undo/Redo, break-selection, duplicate-identifier, placeholder, Pandoc and bold round-trip tests listed above.

Relevant paths: `/home/stesura-dev/stesura-m4rework/crates/stesura-core/src/editing_session.rs`, `/home/stesura-dev/stesura-m4rework/crates/stesura-core/src/manuscript.rs`, `/home/stesura-dev/stesura-m4rework/crates/stesura-core/src/error.rs`, `/home/stesura-dev/stesura-m4rework/crates/stesura-core/src/testing.rs`, `/home/stesura-dev/stesura-m4rework/DEVELOPMENT.md` (ADR-15 at line 367), `/home/stesura-dev/stesura-m4rework/docs/FILE-FORMAT.md`.

## Proposed lessons (for the caller to persist; I cannot write)

- When assessing a "rework to approved ADR" task in Stesura, first diff the ADR's API-break list against the code, because item 10 of ADR-15 was already about 80% landed by the first M4 text and re-planning it would waste a wave.
- When a design needs history across item files, check that the undo unit (`Manuscript`) covers the files the edit writes, because `Action::Text` holds chapters only.