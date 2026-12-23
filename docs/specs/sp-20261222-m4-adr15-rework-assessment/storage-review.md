# Storage review: ADR-15 rework assessment

Scope: crates/stesura-core/src/storage.rs and storage/{manifest,book_file,listing,sidecar,baseline,library_state,metadata_change,structural_command,acceptance}.rs, plus journal.rs (top level; journal/ not reviewed). Static review of origin/main in /home/stesura-dev/stesura-m4rework. No tests were run.

## Summary

The module is well structured: typed paths in `BookFile`, a read-once `Baseline`, an atomic `apply_intent`, damage-tolerant `list`. It is built around three sidecar index files, serde `deny_unknown_fields` TOML and a `markdown` mirror, and ADR-15 reverses all three. Part of item 10 is already done. The gap is mostly in `BookFile`, load/baseline, manifest I/O and the deletion of sidecar.rs. It is not a rewrite of the journal engine.

## Findings by severity

### Critical (design hazards the spec must settle)

1. **A baseline over directories is missing.** Today absence of `annotations.toml`, `notes/index.toml` and `darlings/index.toml` is recorded as `None`, so a sidecar created by an outside tool or by sync is an `ExternalChange` (baseline.rs:17-60, storage.rs:171-173). With one file per item there is no index to record. A note file that sync drops into `notes/` after load would be invisible to every mutator. Fix: `Baseline` also records the sorted file-name set of `sections/`, `notes/` and `darlings/` (a new `BookDir` key next to `BookFile`) and `verify` compares it.
2. **Wave order breaks the build.** Removing `BookFile::{Annotations,NotesIndex,DarlingsIndex}` and sidecar.rs breaks journal/text_save.rs (lines 12-13, 150-200, 230-233), journal/retained.rs (359, 567), journal/record.rs (304) and the tests in baseline.rs and book_file.rs. Wave (b) must edit those call sites in the same commit, or wave (b) is not compilable. Plan this as an explicit cross-wave edit list.
3. **Manifest type vs format-preserving rewrite.** `Manifest`, `Book` and `Chapter` derive `Clone, PartialEq, Eq` with pub fields. They are compared as values (metadata_change.rs:82 `*after == book.manifest`, editing_session.rs:200-204, listing/acceptance tests) and are public through `OpenedBook.manifest`, `ListedBook.manifest` and the UI. A `toml_edit::DocumentMut` is neither `Eq` nor cheap to clone. Fix: keep the typed struct as the value view. Write through a rewrite function `Manifest::rewrite(baseline_text) -> String` that edits a `DocumentMut` parsed from the baseline text. `metadata_intent` already uses the baseline text as `before` (metadata_change.rs:97-102), so this fits. Unknown keys go in a separate `Vec<UnknownKey>` (not in equality) and reach the caller through a load report.

### Important

4. **Version probing is triplicated.** `VersionProbe` plus a parse-twice routine exists in manifest.rs:29, sidecar.rs:74 and journal/retained.rs:201. ADR item 1 adds a fourth use (every item-file header). Create one module `toml_doc.rs`: `split_header`, `check_version` and the unknown-key walk. Error mapping (`InvalidBook` vs `InvalidSidecar`) is a parameter.
5. **Per-item failure policy is undecided.** Today a missing listed body is `InvalidBook` and any bad sidecar fails `load`. With N item files, one truncated or empty note (typical after sync) would block the whole book. STO-11 is marked "later" in the ADR, but item 5 already requires "section data whose marker is missing is kept and listed". The spec must say what load does with an unreadable or invalid item file: fail, or report it in the load result and continue. Recommendation: report in the result, never delete, and never treat empty or missing as deleted.
6. **`OpenedBook.markdown` mirror must go in this rework.** It exists "until TASK-35" (storage.rs:42-48, journal.rs state_after, save_document loop 207-219, metadata_change.rs:130-146). It duplicates `Baseline` text, is the source of `chapter_prose`, and `state_after` returns a 3-tuple for it. Removing it simplifies four sites. `chapter_prose` can read `baseline.text(BookFile::Chapter(id))` or the document body.
7. **`state_after` carries records over and never applies item writes** (journal.rs:~320-330 `placeholders().to_vec()`, `notes().to_vec()`). A journaled write to a note, Darling or section file would leave the in-memory document stale. It must rebuild items from the intent's writes the way it does for chapters.
8. **`BookDocument::new/assemble` takes four collections.** The signature changes in wave (a) when placeholders move into the text. Call sites: storage.rs (create, load), journal.rs state_after, metadata_change.rs apply. Keep them behind one private builder so wave (a) changes one place.
9. **Four overlapping error causes.** `InvalidSidecar` is now a misnomer (sidecar.rs is deleted); it is also used for retained-copy damage (retained.rs:196-213) and in `BookFile::read_text` via `is_sidecar`. Rename to `InvalidItem` (error.rs, error_text.rs, `code()` strings at error.rs:184-197). UI mapping in src/ui/error_text.rs must follow.
10. **`UnsupportedText` narrowing is ambiguous.** Item 10 says "narrowed" but not to what. Current producers: `\r`, NUL, U+FFFC in prose (storage.rs:274, 298; records.rs:29). U+FFFC is the atomic-node offset char (item 4), so rejecting it in typed text is still needed. The spec should list the exact surviving set.
11. **Pandoc CI gate has no home.** application.yml runs on `ubuntu-26.04` runners (lines 30, 56); only container/Containerfile installs Pandoc 3.15. A test that shells out to `pandoc` would be skipped or red on the runner. Decide: install the pinned, checksummed binary in the workflow, or run that job in the image. A skipped conformance test must fail, not pass silently (AGENTS section 5). Also the CI "counted core test floor" (application.yml:87) must be adjusted for deleted sidecar tests; check the threshold before wave (b).
12. **Loose cards must not leak into `BookFile`.** The task excludes loose/ code, and ADR says the feature belongs to its own milestone. Do not add a `Loose` variant; but keep `BookFile` closed-enum so adding one later is one place. (`Section` is needed now.)

### Suggestion

13. **`storage.rs` is 1333 lines, ~500 production and ~830 inline tests.** Complexity is low (~30 branch lines in the first 500 lines). Move tests to `storage/tests.rs` so the production file stays reviewable after the item reader is added.
14. **`Library::load` is ~60 lines and `create` ~70** (storage.rs:134-250), against the 20-line guideline. Split into `read_manifest`, `read_chapters`, `read_items`.
15. **Three near-identical readers** `read_placeholders`, `read_notes`, `read_darlings` (storage.rs:382-451) are deleted by the rework. Do not clone them for sections: one generic `read_item_folder<K>` with a kind-specific header type.
16. **Test-only code in production impl blocks:** `CHAPTER_READS` thread_local inside `load`, `Library::manifest` and `chapter_path` (`#[cfg(test)]`). Acceptable but grows; fold into a test helper module.
17. **Layout literals live in three places:** `chapter_file()` (storage.rs:468), `BookFile::relative_path` and `Manifest::validate`. Make `BookFile` the only owner; `chapter_file` becomes `BookFile::Chapter(id).relative_path()` rendered as a string.
18. **`BookFile` plus private `Tagged` mirror enum** (book_file.rs:28-92) means each new kind touches enum, mirror, two `From`, `relative_path` and the journal validators. Needed because serde internal tags cannot carry a newtype `Uuid`; keep, but add `Section` once and consider struct variants only if more kinds arrive.
19. **Glob `use super::*`** in journal.rs and metadata_change.rs hides dependence on storage.rs private helpers (`chapter_title`, `directory`, `prepared_file`, `durable_create`, `sync_directory`). A small `fsio.rs` (durable create, directory fsync, directory check) follows AGENTS 2.2 and is needed by the new item-folder creation anyway (a first note creates `notes/`).
20. `library_state.rs` still uses `deny_unknown_fields`, drops comments, `SCHEMA_VERSION = 1`. ADR item 1 speaks of "every TOML document of a book"; library.toml is outside it. Leave unchanged, but record that this file is not covered by the unknown-key rule while sync of the library is expected.
21. `listing.rs` duplicates the intent file name (`INTENT_NAME`, tied to the journal by a test). Fine; just move both to one const when `fsio.rs`/layout owner exists.

## Gap table against ADR-15 (this module)

| Item | Current | Required change |
|---|---|---|
| 1 versions, toml_edit | `SCHEMA_VERSION=2` already in manifest.rs, sidecar.rs; serde `toml 0.8`, `deny_unknown_fields` on Book/Chapter/Manifest | Format-preserving read/rewrite, unknown keys preserved and reported, shared version gate for item headers. `toml_edit 0.22.27` is already in Cargo.lock through `toml`; add it as a direct dep at the same version (check deny.toml and flatpak vendoring tests). |
| 2-6 dialect, sections | codec only | Storage: load/save of item files; section data files; orphan-section report; no `annotations.toml` |
| 7 layout | `BookFile` has 8 kinds incl. 3 index files | Remove `Annotations`, `NotesIndex`, `DarlingsIndex`, `is_sidecar`; add `Section(Uuid)` -> `sections/<id>.md`; `Note`/`Darling` become header + body files; directory enumeration with stored `order` |
| 8 one intent shape | `OperationKind` tag + `FileWrite{before,after}`, manifest last: already near this | Journal.rs: keep `validate_operation` dispatch (one validator per kind); drop validators for removed files; `state_after` handles item writes |
| 9 keep-both | `retained.rs`, `RecoveryOutcome::KeptBoth`, `conflicts/<intent>/` exist | Out of this module; only adapt to new `BookFile` kinds |
| 10 API breaks | Done: `list` returns `LibraryListing` with damaged; `recover_pending` returns `RecoveryOutcome`; `ExternalChange` (no `Conflict` left); `encode/decode/ChapterText` not present | Open: sidecar index types removed; placeholder record into the document model; `UnsupportedText` narrowing; `InvalidSidecar` rename |

## Integration points (public items and callers)

- `Library`: `open, create, list, load, save, save_chapter, save_document, append_chapter, set_chapter_title, move_chapter, split_chapter, merge_chapters, has_pending_save, recover_pending, retained_copies, read_retained, library_state, save_library_state`. GTK callers: ui/window.rs, library_view.rs (list, create, load, has_pending_save, recover_pending), editor_view.rs (`save`), smoke files. Core callers: editing_session.rs, manuscript.rs (`from_book`).
- `OpenedBook`: pub field `manifest` read in about 40 places (UI smoke, manuscript.rs:99, editing_session.rs). Keep `manifest.book.*` and `manifest.chapters[i].{id,title,file}` stable. `document()`, `prose()`, `chapter_prose()` used by UI and smoke.
- Types re-exported (storage.rs:31-36): `ChapterDeletion, ChapterMerge, ChapterSplit, RecoveryOutcome, RetainedCopy, LibraryState, BookState, DamageReason, DamagedBook, LibraryListing, ListedBook, Book, BookFormat, Chapter, ChapterKind, Manifest, ChapterMetadataChange, StructuralCommand`. `DamageReason` (4 variants) and `RecoveryOutcome` are matched exhaustively by ui/library_text.rs; new variants force UI text and catalog updates (tests/test_catalogs.py).
- Paths used by UI smoke through `manifest.chapters[0].file` (ui/smoke/recovery.rs, failure.rs, keyboard.rs): safe while `manuscript/<uuid>.md` stays.
- `BookFile` is serialised into `.pending-save.toml` and retained-copy records (`kind = ...`); no version-1 handling, so renamed kinds need no compatibility.
- Per ADR the GTK editor adapts at call sites only: no signature of `save/load/create/list/recover_pending` should change in wave (b).

## Test coverage baseline (counted from source, not executed)

storage.rs 30 tests; acceptance.rs 28; library_state 19; listing 14; baseline 9; manifest 9; sidecar 9; book_file 8; metadata_change 8; structural_command 0 (35-line dispatch, covered through editing_session). Journal tests are not counted here.

Retarget or delete:
- sidecar.rs: all 9 tests (delete).
- storage.rs: `sidecars_and_listed_bodies_load_and_unlisted_bodies_are_ignored` (inverts: every file in `notes/` is now an item), `sidecar_of_another_version_is_unsupported_and_change_nothing`, `malformed_or_duplicate_sidecars_are_invalid_sidecar`, `baseline_reports_external_change_to_any_recorded_file`, `version_2_book_loads_without_rewriting_any_byte`, `load_refuses_version_1_without_modifying_files` (generalise to "other version"), `missing_chapter_and_missing_listed_body_are_not_found`.
- baseline.rs tests use `Annotations/NotesIndex` (lines 96-102, 165, 194, 204); book_file.rs `every_variant [BookFile;8]`, `LITERALS [&str;7]`, sidecar-cells table and symlinked-sidecar-dir test.
- manifest.rs: `probe_version_2_with_unknown_field_is_invalid_book` asserts the behaviour ADR item 1 reverses.
- acceptance.rs: three sidecar edit matrix tests (edited, created, deleted); goldens `full_book` (annotations.toml, notes/index.toml) and `darling_book` (darlings index) in crates/stesura-core/tests/golden/books must be regenerated; element books with placeholder/anchor come from wave (a).
- metadata_change.rs: tests assume `Manifest` equality and `toml::to_string_pretty`; keep, add comment-preservation case.

Missing (add): unknown keys preserved and reported in book.toml and an item header; comments and key order of an unrelated key survive a rename; item file with another `schema_version` refused before any write; item created in an item folder by an outside tool is an `ExternalChange`; orphan section file listed, not deleted; empty/truncated item file per policy (finding 5); header `+++` parsing edge cases (missing close, body with a `+++` line); duplicate order values ordered deterministically; Pandoc conformance over every golden chapter and item body; symlinked `sections/` dir.

## Cyclomatic complexity per file (AGENTS: 500 per file)

Estimated from branch-keyword lines in production code, far below the limit: storage.rs about 30 (tests excluded), book_file.rs about 50 (`read_text` is nested; it shrinks when `is_sidecar` goes), listing.rs about 22, others under 20. Test code excluded. No file is at risk; the real risk is function length (`load`, `create`) and nesting in `read_text` and `Baseline::verify`. Not measured with a tool; stated as an estimate.

## What was done well

- `BookFile` makes path traversal impossible by construction and every path derives from a UUID, which matches ADR item 7 directly.
- `apply_intent` verifies the baseline before staging and updates in-memory state only after the record is cleared, so failures leave the handle consistent. Reusable unchanged.
- Documentation of errors, invariants and loop intent is thorough and matches AGENTS 2.1; `listing.rs` isolates per-book damage cleanly.

## Spec Inputs

**Components and files affected**
- Rewrite: `storage/book_file.rs` (variants, `relative_path`, `read_text`, `Tagged`), `storage/sidecar.rs` (delete, replace by `item_file.rs` for the `+++` header and body plus per-kind header types), `storage/manifest.rs` (toml_edit read/rewrite, unknown-key report), `storage/baseline.rs` (directory-set records), `storage.rs` (`create`, `load`, folder readers, drop `markdown`).
- Adapt: `journal.rs` (`state_after`, `save_document`, `validate_operation`), `metadata_change.rs` (rewrite via baseline text, no markdown rebuild), `listing.rs` (unchanged except unknown-key handling if surfaced), `acceptance.rs` and goldens.
- Touched from journal/ and error.rs: `text_save.rs`, `retained.rs`, `record.rs`, `InvalidSidecar` rename.
- New: `toml_doc.rs` (version gate, header split, unknown keys), `item_file.rs`, `fsio.rs` (optional); a load report type on `OpenedBook`.
- Cargo: direct `toml_edit` dependency at 0.22.27 (same as lock); check deny.toml, Cargo.lock, flatpak vendoring and tests/test_features.py/test_flatpak.py.

**Patterns to follow**
- Typed `BookFile` is the only way to name a file; paths from fixed literals plus hyphenated UUID.
- Read once into `Baseline`, verify under the book lock, refresh state only after the record is cleared.
- One parse function per format with errors that carry no path or text; parse then serialise identity for unchanged files (never rewrite unchanged bytes).
- Doc comments with `# Errors`; per-book damage never fails a library call.

**Anti-patterns to avoid**
- Copying `read_notes` for each new folder; a second enum mirror per kind; a fourth `VersionProbe`.
- Serde `deny_unknown_fields` on any book TOML (contradicts item 1); serialising a whole manifest from the struct on rewrite (drops comments and unknown keys).
- Treating an empty or missing item file as deleted; deleting orphan data; `use super::*` for new modules.
- Adding loose/ or characters kinds now; adding speculative variants.

**Integration constraints**
- Keep public signatures of `Library` and `OpenedBook.manifest` stable (UI adapts at call sites only); changes to `DamageReason`, `RecoveryOutcome` and `Error` ripple into ui/library_text.rs, ui/error_text.rs and catalogs.
- Item-file layout and header keys: ADR item 7; exact keys are fixed per feature, only `schema_version` and `kind` are fixed now (docs/FILE-FORMAT.md). Lists order by stored value; ties by UUID for determinism.
- `BookDocument` constructor signature is owned by wave (a); storage must construct it in one place.
- `FILE-FORMAT.md` changes in the same commit as format changes (ADR).

**Tech debt that blocks or complicates the rework**
- `markdown` mirror and `state_after` tuple (finding 6, 7); layout literals in three places; three `VersionProbe` copies; per-kind `Tagged` mirror; storage.rs mixed production/test size; no directory-level baseline (finding 1); undecided per-item failure policy (finding 5); Pandoc not available on CI runners (finding 11).

**Test coverage baseline**
- About 134 tests in the reviewed files, strong on external change, symlink, version and atomic-write cases; nothing for unknown keys, item folders, directory-level change detection or Pandoc. Fixtures: crates/stesura-core/tests/golden/books (25 books) need regeneration for the new layout. A third of the sidecar-specific tests are deleted outright; retarget the rest per the list above.
