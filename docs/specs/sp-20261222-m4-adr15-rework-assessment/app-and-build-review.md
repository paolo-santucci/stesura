The report was not written to `/home/stesura-dev/stesura/docs/specs/sp-20261222-m4-adr15-rework-assessment/app-and-build-review.md`. This role has no edit grant, so the caller needs to persist the text below. Everything comes from reading the code. I ran no tests, lint or builds. `pandoc 3.15` is installed at `/usr/local/bin/pandoc` on this host.

# App-and-build review: M4 rework to ADR-15 (revised 2026-12-22)

Worktree: `/home/stesura-dev/stesura-m4rework`, at origin/main `467ab0a`. Scope: `src/`, `tests/`, Cargo files, `deny.toml`, `flatpak/`, workflows. Core files are cited where the GTK layer depends on them.

## Summary

The GTK layer is thin and well isolated. It touches only the high-level `Library` and `OpenedBook` API, error enums, `RecoveryOutcome`, `LibraryListing` and `DamageReason`.

Several ADR-15 item 10 API breaks are already in the code:
- `Library::list` returns a `LibraryListing` with damaged entries.
- `recover_pending` returns a `RecoveryOutcome`.
- `Error::ExternalChange` exists.
- `markdown::encode`/`decode` and `ChapterText` are gone. Only `parse_body`, `parse_chapter`, `serialise_body` and `serialise_chapter` remain.
- `RecoveryOutcome::KeptBoth` and `conflicts/<intent-uuid>/` retention exist (`journal/retained.rs`).

The real gap is the codec, the document model, the sidecar and manifest layer, and the TOML tooling. The GTK impact is small, with one exception: the smoke fixture that hand-writes a journal intent.

## Findings by severity

### Critical (blocks the rework or its gates)

**C1. No Pandoc in the application CI job, and no conformance test exists.**
- `application.yml` runs the `checks` job on bare `ubuntu-26.04`. Its "Native dependencies" step installs GTK, `xvfb`, `gettext` and similar, but not Pandoc.
- Pandoc 3.15 is only in the container image (`container/Containerfile` lines 43-98, checksum pinned), which the `container.yml` smoke test exercises.
- A core test that shells out to `pandoc` will fail or skip in `checks`. Both are unacceptable: a skip counts as "not run".
- The counted-test step asserts `ignored -eq 0` and `passed -ge 428`. An `#[ignore]`d Pandoc test breaks that gate.
- Fix: add a CI step that downloads `pandoc-3.15-linux-amd64.tar.gz` with the same `PANDOC_SHA256` as the Containerfile, and verifies it with `sha256sum -c`. Do not use `apt` Pandoc, because its version differs.
- Make the test fail loudly if `pandoc` is missing in CI, for example when `CI=true` is set. Locally, either skip with a printed notice or require it.
- Raise the `428` floor deliberately in the same commit as the new tests.
- Prefer a Python contract test (`tests/test_pandoc_conformance.py`, run alongside `test_packaging.py`) or a core integration test. Either way it needs a pinned version check, `pandoc --version | head -1` equal to `3.15`.
- Pandoc must also be installed before `Core tests (counted)`, or the Python test must run in its own step.
- Core tests run in the "Core tests" step, in the `checks` job only. `container.yml` does not run `cargo test`.

**C2. `toml_edit` is not a direct dependency, and the strict unknown-key checks are still everywhere.**
- Workspace dependencies are `toml = "0.8"` and `serde`. `Cargo.lock` already holds `toml_edit` 0.22.27 (pulled in by `toml` 0.8) and 0.25.21, so a vendored crate exists.
- The new direct dependency should be the version `toml` 0.8 already pulls in, to avoid a duplicate. `deny.toml` has `multiple-versions = "warn"`, so a duplicate warns but does not fail.
- Add `toml_edit` to `[workspace.dependencies]` and to `stesura-core` only. The root crate does not need it.
- Verify `cargo deny` still passes. The licence allow-list is MIT, Apache-2.0, GPL-3.0-only, Unicode-3.0 and Apache-2.0 WITH LLVM-exception, and `unused-allowed-license = "deny"` would flag any entry that becomes unused.
- `flatpak/prepare.sh` uses `cargo vendor --locked`, so it follows `Cargo.lock` automatically. `tests/test_flatpak.py` is the manifest contract, so check it does not pin the crate list.
- The Flatpak build is offline, so lockfile and vendoring changes are only proven by the dispatched Flatpak workflow on the exact SHA. Pushing and dispatching need owner authorization.
- `#[serde(deny_unknown_fields)]` is used on every TOML struct:
  - `manifest.rs` lines 34, 44, 53.
  - `sidecar.rs` lines 28, 37, 47, 55, 64, 79, 87, 95.
- ADR-15 item 1 says unknown keys are preserved and reported, and the strict check is removed only together with the `toml_edit` move. Do both in one commit, or a book with one extra key stays unopenable.

### Important

**I1. Codec gap (markdown module).** The module is about 3,200 lines. Today:
- `Mark` is `Emphasis | Underline | Strike`, with no `Bold`. `***x***` is not modeled.
- `Block` is `Paragraph | SceneBreak(SceneId) | Unknown`, and `serialise.rs` line 28 writes `*** {#s-<uuid>}`, which is the first-text form. ADR-15 item 5 requires:
  - a marker paragraph `[]{#s-<uuid>}` at the start of each section;
  - a bare `***` as the boundary;
  - the first section marked without a `***`;
  - an empty section as a marker-only card;
  - markers typed only at the chapter start or after `***`, otherwise Unknown.
- The model needs a section identity on `Block` or a `Section` grouping, and a bold `Mark`. This is the main design decision for the spec.
- `ParagraphStyle::{Body, Poetry, Flush}` exists. Verse is a Pandoc line block (`| ` lines), and the serialiser golden test expects `| verse` and a bare `|`. Re-check stanza grouping, so that one stanza is one block of consecutive `| ` lines.
- Placeholders are `Inline::Placeholder(PlaceholderId)` with no text, written as `[]{#p-uuid}` (`serialise.rs` line 106, `inline.rs` line 596). ADR-15 requires `[reminder]{#p-<uuid> .placeholder}` with the reminder inline. This is the item 10 "placeholder record moves into the document model" change.
- The generic bracketed span `[text]{attributes}` with unknown attributes is a typed span that keeps its attribute bytes and leaves its text editable. This is new scanner behavior (item 3).
- Offsets are one U+FFFC per atomic node, and a placeholder's own text is not visible. Check `document/offsets.rs` (440 lines) against that.
- Golden and property files to retarget:
  - `crates/stesura-core/tests/golden/chapters/*` (for example `scene_break.md`);
  - the `properties.rs` expected-block table (`"block:scene"`);
  - the escape tests.

**I2. Sidecar and layout gap (`storage/sidecar.rs`, 473 lines, with `manifest.rs` and `book_file.rs`).**
- Today there are index files with TOML structs (`notes`, `darlings`, `annotations`/placeholders indexes), and `BookFile` addresses them.
- ADR-15 item 7 drops them: no `annotations.toml`, no index at all.
- New item files with `+++` TOML headers and Markdown bodies:
  - `sections/<uuid>.md`
  - `notes/<uuid>.md`
  - `darlings/<uuid>.md`
  - `loose/<uuid>.md`
  - `.deleted-<chapter-uuid>.toml` (check how it is written today).
- `schema_version = 2` is already the number in `manifest.rs`, `sidecar.rs` and the journal.
- Per item 7, `loose/` is "format only" and the feature belongs to a later milestone. Item 8's "no loose/ code" scoping is the safer reading. Do not write a loose module. Keep only the `BookFile` kind or path validation if the journal must name it.
- Types to replace: the sidecar index structs, the `parse_notes_index` and `parse_darlings_index` functions, and the corresponding `BookFile` variants.
- Needed in their place: an item-file reader and writer (split the header at `+++`, `toml_edit` for the header, `markdown` for the body) and ordered listing by a stored order value.
- `manifest.rs` and `metadata_change.rs` (line 114, `toml::to_string_pretty`) must move to `toml_edit` so unknown keys survive. The 238-line manifest is small; keep it focused.

**I3. Journal (items 8 and 9).** `journal/record.rs` already has one `Intent { id, operation: OperationKind, writes: Vec<FileWrite> }` shape with before and after bytes. Verify two things:
- The `OperationKind` and `BookFile` kinds cover the new item files (note, darling, section) and that the manifest is written last.
- `retained.rs` (645 lines) mirrors the intended path under `conflicts/<intent-uuid>/` with a `record.toml`. Item 9 says "writes Stesura's intended bytes to conflicts/<intent-uuid>/ with a record". Check that keep-both leaves the on-disk files untouched.
- Write the `conflicts/` record with `toml_edit`, or keep `toml` for the machine-owned journal. Unknown-key preservation matters only for user-visible TOML, so a deliberate choice is acceptable.

**I4. The smoke fixture writes the journal wire format by hand.**
- `src/ui/smoke/failure.rs` lines 145-190 (`write_text_intent`) hard-codes `schema_version`, `operation = "text"`, `file.kind = "chapter"` and the field names. It uses `serde` and `toml` directly in the root crate. Its doc comment admits the storage API offers no way to stage an intent.
- It couples the GTK smoke to the core's private wire format. Any rework of the intent shape (item 8) silently breaks it.
- `recovery.rs` line 26 and `failure.rs` line 125 also hard-code `.pending-save.toml`. `failure.rs` lines 60-63 rewrites the manifest `schema_version = 2` to `1` to fake an old book. That is acceptable, since there is no v1 handling and "version 1" survives only as an unsupported-version test.
- Fix: expose a `#[cfg(feature = "fixture")]` staging helper in core (`testing.rs` exists, 204 lines) and remove the root crate's direct `serde`, `toml`, `uuid` and `tempfile` use where possible. The root crate otherwise needs them only for `Uuid`.

**I5. `UnsupportedText` narrowing and error-text mapping.**
- `src/ui/error_text.rs` maps every `Error` variant with an exhaustive match and a leak test (forbidden `.toml`, `/`, `{`). It already has `ExternalChange` and `InvalidSidecar`.
- If `InvalidSidecar` is renamed to an item-file error, or `UnsupportedText` is narrowed or removed, update `error_text.rs`, its test list (lines 44-80) and the catalogs in `po/`. `tests/test_catalogs.py` (838 lines) fails on a missing or stale msgid, and `sh po/update-pot.sh` needs GNU gettext.
- The Italian smoke (`--expect-locale it`) and the golden file depend on the same strings.
- A new "unknown keys reported" notice (item 1) and the duplicate-section notice (item 5) need new `gettext` strings and an Italian translation. Decide whether the notice reaches the UI now. If not, state it as a core-only report.

### Suggestion

**S1. The editor stays single-chapter.**
- `editor_view.rs` (191 lines) calls `book.prose()` and `library.save(book, &text)` with the 800 ms autosave. It does not use `Manuscript` or `EditingSession`.
- Section markers and `***` are core-model concerns. Check what `prose()` returns for a marked section: a marker must not appear as visible text in the GTK buffer (offsets exclude markers). `save` re-serialises the buffer, so section identity must survive a plain-text save. Today it likely survives only if the marker is regenerated, so test a save of a book with markers.
- `Library::save` refuses multi-chapter books (`MultiChapterUnsupported`). This is unchanged by the rework.

**S2. Smoke golden.** `tests/golden/smoke-en.txt` (5 lines) prints only fixed status strings. It changes only if a smoke label changes, so it is low risk. Do not edit it casually, because CI diffs it.

**S3. `storage.rs` is 1,333 lines.** It holds `OpenedBook`, `Library` and about 38 test markers. It is the one very large file in the layer I read. Do not add item-file code there; use the new module (AGENTS.md section 2.2). I did not measure its cyclomatic complexity, and the 500 aggregate limit is not claimed met.

## Cyclomatic complexity risk (unmeasured; line counts only)

| File | Lines | Note |
|---|---|---|
| `storage.rs` | 1333 | Highest risk, and the tests inflate it |
| `editing_session.rs` | 1433 | Outside this rework, but it consumes `Manuscript` |
| `document/edit.rs` | 955 | Touches blocks and sections |
| `markdown/properties.rs` | 808 | Test and golden table |
| `storage/acceptance.rs` | 784 | Tests |
| `markdown/inline.rs` | 775 | New bold, `***x***` and generic span work lands here |
| `storage/library_state.rs` | 727 | |
| `document/book.rs` | 723 | |
| `markdown/parse.rs` | 593 | Section-marker rules land here |

Add a new file for the item-file codec and the span scanner rather than growing `inline.rs`. No cyclomatic tool is configured in CI, so any claim of compliance must be disclosed as unmeasured.

## What was done well

- The GTK layer is genuinely thin, with exhaustive matches and no wildcard on `RecoveryOutcome` and `Error`. A rework that preserves the public names touches only a few call sites.
- Locale and error text are guarded by tests (a leak check for paths and `.toml`, and catalog gates).
- CI is strong: counted test floor, GTK-free core check, Android target build, cargo-deny with a negative-policy check, and a committed lockfile gate.

## Verdict

REQUEST CHANGES to the plan before implementation, on C1 and C2, which are build and CI gaps. There is no defect in the shipped code to fix first.

## Spec Inputs

**Components and files affected**
- Core: `markdown/{inline,parse,serialise,escape,canonical,properties}.rs`, `document/{model,records,offsets,edit,book}.rs`, `storage/{sidecar,manifest,book_file,metadata_change,listing}.rs`, `storage/journal/{record,replay,retained}.rs`, and `storage.rs` (trim it, do not grow it).
- Root crate: `src/ui/smoke/failure.rs` (hand-written intent), `src/ui/smoke/recovery.rs`, `src/ui/error_text.rs`, `src/ui/library_text.rs`, `po/*` (`.pot` and `it.po`, `en.po`), and `tests/test_catalogs.py` if strings change.
- Build and CI: `Cargo.toml` (workspace dependency), `crates/stesura-core/Cargo.toml`, `Cargo.lock`, `deny.toml` (verify only), `.github/workflows/application.yml` (Pandoc step, test floor), and a new Pandoc conformance test (Python or Rust integration).
- Flatpak: `flatpak/prepare.sh` is automatic. Dispatch `flatpak.yml` on the exact SHA with owner authorization after the lockfile change.
- Docs updated in the same commits (ADR-15 consequences): `docs/SPECIFICATION.md` section 14.1 and 14.2, the SP-spec M4 grammar, `docs/references/pandoc.md`, `DEVELOPMENT.md` checkpoint, and `docs/FILE-FORMAT.md`.

**Patterns to follow**
- A new job gets a new module (AGENTS.md 2.2). Put the item-file codec (`+++` header plus Markdown body) in its own file. Keep `toml_edit` use inside the persistence module.
- Exhaustive matches without wildcards on `Error`, `RecoveryOutcome` and `DamageReason`, which force the UI to word every new case.
- One intent shape, with the manifest write last, as in `record.rs`.
- Typed-or-unknown parsing, where parse then serialise is the identity.
- Pandoc is the reference reader. Install the pinned 3.15 with a checksum, and fail loudly in CI when it is missing.

**Anti-patterns to avoid**
- Do not keep `deny_unknown_fields` on user-visible TOML after the `toml_edit` move.
- Do not hand-write wire formats in GTK smoke code. Stage test intents through a core `fixture` helper.
- Do not add `loose/` code, sidecar indexes or `outline.toml`. No title in file names.
- Do not use `#[ignore]` or a silent skip for Pandoc. The counted-test gate requires ignored == 0.
- Do not use apt Pandoc (version drift), and do not weaken the test floor.

**Integration constraints (public API callers)**
- `Library::{open, create, load, save, list, recover_pending, has_pending_save}`: the root crate calls these from `window.rs`, `library_view.rs`, `editor_view.rs` and the smokes (`smoke.rs`, `keyboard.rs`, `failure.rs`, `projected_group.rs`).
- `OpenedBook::{prose, document, manifest}`: used by `editor_view.rs`, `smoke.rs` (exact UTF-8 round trip) and `failure.rs` (`book.manifest.chapters[0].file`, `.id`).
- `LibraryListing`, `ListedBook`, `DamagedBook`, `DamageReason`, `BookState`: used by `library_view.rs`. `DamageReason` has four variants today. A new reason, such as an item-file error, needs a string in `library_text.rs`, an Italian translation and a catalog update.
- `RecoveryOutcome::{NothingPending, Replayed, KeptBoth{retained}}`: used by `library_text.rs`, `library_view.rs` line 245, `recovery.rs`, `locale_check.rs` and `failure.rs`. Keep the variant names, or update all five.
- `LibraryState`, `FeatureRegistry` and `library.toml` are unrelated to the book format. Do not touch them.
- `editing_session::{EditingSession, ProjectedGroup, ProjectedEdit}` and `Manuscript`: used only by `projected_action.rs` and `smoke/projected_group.rs`. Check their offset and Unicode assertions against the new U+FFFC rules.
- The core must stay GTK-free (CI greps `cargo tree`) and must build for `aarch64-linux-android`.

**Tech debt that blocks or complicates the rework**
- The hand-built journal fixture in `failure.rs` (I4).
- No Pandoc in the `checks` job and no conformance test (C1).
- Strict `deny_unknown_fields` TOML and no `toml_edit` dependency (C2).
- Large files: `storage.rs` at 1,333 lines, plus 700-1,000-line `inline.rs` and `edit.rs`, with no complexity tooling.
- Golden chapter fixtures under `crates/stesura-core/tests/golden/` encode the first-text grammar. Regenerate them deliberately and review them against Pandoc output.
- The ADR "Recorded for later" items (STO-11 tolerant loading, `requires` list, `README.txt`) are not part of this rework. Do not let them leak in.

**Test coverage baseline**
- The core test floor is at least 428 passing and 0 ignored (counted in CI). Raise it deliberately.
- Distribution (counting `#[test]`/`#[cfg(test)]` markers per file): `storage.rs` 38, `editing_session.rs` 31, `acceptance.rs` 28, `edit.rs` 27, `library_state.rs` 24, `parse.rs` 21, the journal merge and deletion tests 17 each, `listing.rs` 15, `record.rs` 15, `retained.rs` 14, `properties.rs` 12 plus its golden table, `manuscript.rs` 12, `book.rs` 12, `text_save.rs` 11. The journal also has fault-matrix and switchover tests.
- GTK is covered only by `--smoke` (stdout diffed against `tests/golden/smoke-en.txt`), the Italian smoke, and `keyboard_smoke.py` (410 lines). Python contract tests: `test_packaging.py`, `test_flatpak.py`, `test_features.py`, `test_catalogs.py`.
- Missing today: any Pandoc conformance test; `toml_edit` unknown-key preservation and rewrite-identity tests; bold and `***x***` round trips; section-marker and first-section cases; item-file read and write and interruption tests for notes, darlings and sections; placeholder text escape and offset tests; a typed-span-with-unknown-attributes test; a duplicate-section-identifier case; a GTK save of a marked chapter.
- Tests to retarget: the `serialise.rs` golden assertion (`*** {#s-…}`), `properties.rs`, `parse.rs` section tests, `sidecar.rs` tests (lines 300-460, written for index files), the `fault_matrix` and `journal` tests that name file kinds, `failure.rs` and `recovery.rs` smokes, and the `error_text` and `library_text` test lists.

**Open questions for the caller**
- Which module owns section identity: a `Block::Section` or a section field on a paragraph? This is a model decision and belongs to wave (a).
- Should the new "unknown keys" and "duplicate section" notices reach the UI in this rework, or stay core-only? That decides the `gettext` and catalog work.
- Will the owner authorize a Flatpak workflow dispatch on the final SHA, given the lockfile change?

**Memory reflection (proposed lessons, not persisted)**
- When assessing Stesura, check the code against the ADR before assuming the whole API still needs to change. Item 10 was mostly done already: `list`, `recover_pending`, `ExternalChange` and the codec removal exist.
- The root crate's smoke fixtures hand-write the core's private wire formats. Flag this coupling on every journal or format change.