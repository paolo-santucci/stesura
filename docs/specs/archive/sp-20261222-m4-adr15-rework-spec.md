> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] M4 rework to the approved ADR-15 (revised 2026-12-22)

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 4
```

**Date**: 2026-12-22
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: pending
**Status**: archived
**Archived-date**: 2026-12-23
**Plan ref**: `docs/plans/sp-20261222-m4-adr15-rework-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section.
     Why does this work exist? What user or system problem does it solve?
     Be specific: who is affected, how often, what breaks or is missing.
     If parent_spec is set, ground this section in the parent's §1 and the
     relevant milestone's FRs — do not reinvent context. -->

The parent specification (`docs/specs/lp-20261217-stesura-1-0-spec.md`) plans Stesura to 1.0 and sets Milestone 4 (content model and on-disk format freeze, generalised journal, conflict resolution, library resilience) with parent FR-06 to FR-10. A first M4 text was merged as 208dcf8 and its spec is archived at `docs/specs/archive/sp-20261220-m4-versioned-format-lossless-roundtrip-spec.md`. On 2026-12-22 the owner approved a revised ADR-15 (`DEVELOPMENT.md`, "ADR-15"; reader's description in `docs/FILE-FORMAT.md`) that changes the grammar, the layout and the journal file kinds. This SP-spec stands alone and describes the rework of M4 to that ADR. M5 (editing session) starts only after this rework (ADR-15 Consequences).

### 1.1 Current state (from the code assessment)

- **Mostly landed.** ADR-15 items 8, 9 and 10 (one intent shape, keep-both recovery, `Library::list` returning a listing with damaged entries, typed `RecoveryOutcome`, `ExternalChange`, removal of `markdown::encode`/`decode` and `ChapterText`) are already largely in the code. They are not re-planned as a rewrite: this spec requires them to keep working on the new layout and to close the gaps found.
- **Codec and document model.** The codec reads the first-text grammar: there is no bold or `***x***`, no section marker or first section identity, no verse stanza block (poetry is per paragraph), the inline placeholder carries no text (it lives in `annotations.toml` as a record), there is no generic span with unknown attributes, bare `***` loads as an unknown block, and section breaks are written as `*** {#s-<uuid>}`, which Pandoc reads as literal text. The escape table is derived from CommonMark and is unverified against Pandoc.
- **Storage.** Notes, placeholders and Darlings are shared sidecar index files that collect sync conflicts. TOML documents use strict `deny_unknown_fields`, so one unknown key stops a book from opening. `toml_edit` is not a dependency. The baseline records absent index files, not item folders. The journal names sidecar file kinds.
- **Recovery gaps.** A symlinked, non-regular or non-UTF-8 destination and a divergence found mid-publish can abort recovery with an error instead of keeping both versions.
- **Shell.** The GTK editor is a single-chapter `GtkTextView` that uses only `Library::{load, save, list, recover_pending}` and `OpenedBook::prose()`; it does not use `EditingSession` or `Manuscript`. `src/ui/smoke/failure.rs` writes journal intent TOML by hand. Changes to `DamageReason`, `RecoveryOutcome` or `Error` reach `ui/error_text.rs`, `ui/library_text.rs`, the gettext catalogs and `tests/golden/smoke-en.txt`.
- **Verification.** The core has 431 tests (CI floor 428, ignored 0), 25 golden books, 23 chapter goldens and 12 property tests. There is no Pandoc step in the CI `checks` job and no conformance test. Pandoc 3.15 is on the development host and in the container image.

### 1.2 Problem

The first-text format has faults that the owner found on review (ADR-15 Context): the first section of a chapter has no identity, bold is missing, shared index files collect sync conflicts when the library is synced between machines, a span with an unknown attribute freezes its text, and one unknown TOML key stops a whole book from opening. Building the editing session (M5), notes, Darlings and the editor on this base would force rework of offsets, history and the journal later (parent risks R-04, R-13). The format may change without migration now, because no real writing exists (D-08), and not after.

### 1.3 Who is affected

The author, on every load, autosave and recovery, and downstream milestones M5 to M7, which consume the document model, the offset rules, the item-file layout and the journal. The owner decides what is published.

### 1.4 Scope boundary

**In scope** (three waves in one short plan, one compile unit)
- Wave (a), codec and document model: the Pandoc Markdown subset of ADR-15 item 2 (italic, bold, bold plus italic, underline, strike, flush, verse stanza, section break), section markers and the first section, note anchors, inline placeholders with their text, the generic span, canonical-or-unknown parsing, offsets, and a Pandoc-driven escape table.
- Wave (b), storage layout and manifest: one TOML-headed file per item, `toml_edit`, `schema_version = 2` everywhere, notes, Darlings and section item files with core read, write and journal support only, no sidecar indexes and no `loose/` code, a directory-level baseline and a per-item failure policy.
- Wave (c), journal and recovery: one intent shape naming the new file kinds, the `conflicts/<intent-uuid>/` keep-both directory, and recovery of non-regular and mid-publish divergences.
- A Pandoc conformance test, required in CI and skipped locally only with an explicit message when `pandoc` is absent.
- Adaptation of the GTK shell at call sites only, with no behavior change.
- Re-evidence of MC-01 (property and golden round-trip laws) and MC-02 (fault-injection matrix) on the exact candidate SHA.
- Updates of `docs/SPECIFICATION.md` §14.1 and §14.2, `docs/FILE-FORMAT.md`, `docs/references/pandoc.md` and the `DEVELOPMENT.md` checkpoint in the same commits as the code.

**Out of scope**
- Any UI to create, list, edit or delete notes, Darlings or section files, and any reader beyond the core model and journal (M7).
- `loose/` cards, characters or any other new item kind, `outline.toml`, and sidecar indexes.
- Migration of format version 1 data, and handling of version 1 books (ADR-15 item 1; D-08).
- Changes to `EditingSession` public signatures, its history unit and flush policy (M5); item-file writes are not in Undo history.
- Editor, sheets, banner-based error UX and any other GTK editing change (M6).
- The "recorded for later" items of ADR-15: tolerant loading of incomplete synced folders (STO-11), listing sync conflict copies, keeping the journal outside the synced folder, opening a newer book read-only, a `requires` list, `README.txt`, merge by identifier from a common ancestor, and the adjacent-conflict-chapter behavior of STO-05.
- Pushing, opening a pull request, dispatching the Flatpak workflow and observing exact-SHA CI, until the owner authorizes them.

### 1.5 Vision alignment

Aligned with P2 (no word lost silently), P3 (files readable in a text editor and by Pandoc), P6 (unknown content kept), D1 (data safety first), D5 (core stays GTK-free), B2 (item files arrive with their modules) and NG4 (lists, tables, links and images already in a file are preserved as unknown content). Library sync by other tools is expected and is not a Stesura sync (NG2 respected). The accepted cost that another Markdown tool shows the `+++` header of an item file as text is recorded in ADR-15. No non-goal is violated and no vision gap was found.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

Wave (a) is FR-01 to FR-25, wave (b) FR-26 to FR-43, wave (c) FR-44 to FR-57, cross-cutting FR-58 to FR-67. The parent FR in brackets is the milestone requirement each row serves.

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | The codec parses `**x**` as a typed bold mark and `***x***` as bold plus italic, and serialises each in that single spelling. (parent FR-06) | Must |
| FR-02 | Underscore emphasis `_x_` and `__x__` load as unknown nodes holding their raw bytes. (parent FR-07) | Must |
| FR-03 | The codec keeps italic `*x*`, underline `[x]{.underline}`, strike `~~x~~` and flush `[x]{.flush}` as typed nodes, each in its ADR-15 spelling. (parent FR-06) | Must |
| FR-04 | A block of consecutive lines that each start with `\| ` is one typed verse stanza. (parent FR-06) | Must |
| FR-05 | A text edit inside a stanza line leaves a stanza that serialises as consecutive `\| ` lines and parses back to an equal model. (parent FR-06) | Must |
| FR-06 | A line `***` alone is a typed section break. (parent FR-06) | Must |
| FR-07 | A section marker `[]{#s-<uuid>}` alone in its block is typed at the start of a chapter or directly after a `***`, and anywhere else, or as a second marker in the same section, it is an unknown block. (parent FR-06) | Must |
| FR-08 | The first section of a chapter carries its identity as data on the body, and no zero-width block represents a marker. (parent FR-06) | Must |
| FR-09 | A bare `***` with no marker after it loads as a typed break whose section gets an identifier at the next edit of that chapter and never on opening. (parent FR-06) | Must |
| FR-10 | A section with a marker and no other block is kept as an empty section through parse and serialise. (parent FR-06) | Must |
| FR-11 | When two sections of one chapter carry the same identifier, both boundaries and both sections are kept on load and the first keeps the identifier. (parent FR-07) | Must |
| FR-12 | At the first edit of a chapter with a duplicate section identifier, the later section receives a new identifier and a copy of the section data, and the core reports it. (parent FR-07) | Must |
| FR-13 | The reassignment of a duplicate section identifier waits while a sync conflict copy of that chapter exists in the book folder. (parent FR-07) | Could |
| FR-14 | A note anchor `[]{#a-<uuid>}` is a typed atomic inline node that keeps its identifier across edits, save and reload. (parent FR-06) | Must |
| FR-15 | A placeholder `[reminder]{#p-<uuid> .placeholder}` is a typed inline node that holds its reminder text, escaped like prose, in one paragraph at most. (parent FR-06) | Must |
| FR-16 | A placeholder with an empty reminder `[]{#p-<uuid> .placeholder}` is a typed placeholder. (parent FR-06) | Should |
| FR-17 | Resolving a placeholder removes its span from the chapter text as one edit that Undo restores byte for byte. (parent FR-06) | Should |
| FR-18 | A bracketed span `[text]{attributes}` with unknown attributes is a typed span that keeps its attribute bytes verbatim and whose inner text stays editable. (parent FR-07) | Must |
| FR-19 | Serialising the parse of any valid UTF-8 source reproduces that source byte for byte. (parent FR-07) | Must |
| FR-20 | Loading a book and saving it without edits leaves every book file byte-identical on disk. (parent FR-07) | Must |
| FR-21 | An edit that would split or alter an unknown node or an atomic node is refused with a typed error and leaves the document unchanged. (parent FR-07) | Must |
| FR-22 | Offsets count one U+FFFC per atomic node (section break, note anchor, placeholder, unknown block) over Unicode scalar positions. (parent FR-06) | Must |
| FR-23 | Offsets exclude markup, section markers, placeholder reminder text and chapter titles from visible text. (parent FR-06) | Must |
| FR-24 | Every prose character sequence that Pandoc 3.15 reads as markup is escaped by the serialiser, so prose read by Pandoc yields its original visible text. (parent FR-07) | Must |
| FR-25 | The placeholder record, the annotations file and the first-text vocabulary (`SceneId`, `annotations.toml`, `resolved`) no longer exist in the model or in storage. (parent FR-06) | Must |
| FR-26 | Every TOML document of a book carries `schema_version = 2`, and a document with another version is refused before any write. (parent FR-06) | Must |
| FR-27 | TOML documents are read and rewritten with `toml_edit`, which keeps unknown keys, comments and key order of the parts it does not change. (parent FR-07) | Must |
| FR-28 | Unknown TOML keys are reported in the load report and never cause a book or item to be refused. (parent FR-07) | Must |
| FR-29 | Section, note and Darling item files live at `sections/<uuid>.md`, `notes/<uuid>.md` and `darlings/<uuid>.md`, named by a typed kind and a hyphenated lowercase UUID only, never by a title. (parent FR-06) | Must |
| FR-30 | An item file is a TOML header between two `+++` lines, a blank line and a body in the ADR-15 Markdown dialect. (parent FR-06) | Must |
| FR-31 | A section file exists only for a section that has something to store, and its identifier is its file name and is not repeated inside. (parent FR-06) | Must |
| FR-32 | A note header holds its target (book, chapter, section or anchor) and its order, and notes are listed by stored order with ties broken by UUID. (parent FR-06) | Must |
| FR-33 | A Darling header holds its origin (chapter, section and nearby words), and cutting text to a Darling leaves no mark in the chapter text. (parent FR-06) | Must |
| FR-34 | The core creates, rewrites and removes note, Darling and section files through the journal with no UI. (parent FR-06) | Must |
| FR-35 | The library neither reads nor writes sidecar index files such as `annotations.toml`, a notes or Darlings index, or `outline.toml`. (parent FR-06) | Must |
| FR-36 | The core has no type, path or reader for `loose/`, and a `loose/` folder inside a book is neither read, modified nor deleted. (parent FR-06) | Must |
| FR-37 | Section data whose marker is missing from the chapter is kept, listed in the load report and never deleted. (parent FR-07) | Must |
| FR-38 | The baseline records the file names and bytes of each item folder, so an item added, changed or removed on disk since opening makes a mutation fail with `ExternalChange` before any write. (parent FR-09) | Must |
| FR-39 | A missing or empty item file or item folder is never read as the deletion of its records. (parent FR-07) | Must |
| FR-40 | One damaged item file does not stop a book from opening, and the load report names its kind, UUID and a typed reason. (parent FR-10) | Must |
| FR-41 | A damaged item file is never rewritten or deleted, and a mutation that targets it is refused with a typed error. (parent FR-07) | Must |
| FR-42 | Listing the library returns every healthy book and a typed entry for each damaged book, and one damaged book never makes the listing fail. (parent FR-10) | Must |
| FR-43 | A book with a pending intent is listed as recoverable and distinct from a damaged book. (parent FR-10) | Must |
| FR-44 | Every multi-file and manifest operation uses one intent shape: an operation tag and ordered file writes, each with before and after bytes, with the manifest written last. (parent FR-08) | Must |
| FR-45 | The file kinds an intent names are chapter, manifest, section, note and Darling, each through a typed `BookFile` with paths built only from a kind and a validated UUID. (parent FR-08) | Must |
| FR-46 | Replaying an intent that creates, rewrites or removes item files any number of times yields the same final state. (parent FR-08) | Must |
| FR-47 | A pending intent blocks loading and mutation of its book until it is recovered. (parent FR-08) | Must |
| FR-48 | Text batch save, chapter append, split, merge, delete, restore and metadata change run through the one intent shape with unchanged observable results. (parent FR-08) | Must |
| FR-49 | A test-only mechanism fails any operation at each numbered journal step, for every operation type including item-file operations. (parent FR-08) | Must |
| FR-50 | After a failure at any journal step, recovery leaves a book that loads and contains every word flushed before the failure. (parent FR-08) | Must |
| FR-51 | When any destination of a pending intent holds neither its recorded old nor its new bytes, recovery keeps every on-disk file, writes the intended bytes to `conflicts/<intent-uuid>/` with a record, clears the intent and reports kept both. (parent FR-09) | Must |
| FR-52 | A destination that is a symlink, a non-regular file or not valid UTF-8 is treated as diverged and handled by keep-both, not by aborting recovery. (parent FR-09) | Must |
| FR-53 | Divergence found after some writes of an intent are already published ends in keep-both with every published and every diverged file kept and the book openable. (parent FR-09) | Must |
| FR-54 | The core enumerates retained copies and no later operation deletes or overwrites one. (parent FR-09) | Must |
| FR-55 | Recovery returns a typed outcome that distinguishes nothing pending, replayed, and kept both with the number of retained copies. (parent FR-09) | Must |
| FR-56 | A mutation on a book that changed on disk since it was opened is refused with `ExternalChange`, distinct from any recovery outcome, and no file is modified. (parent FR-09) | Must |
| FR-57 | Orphan temporary files left by an interrupted write are ignored by listing and loading and are never read as content or deleted. (parent FR-08) | Should |
| FR-58 | A conformance test reads every golden chapter, every item-file body and a seeded generated corpus with `pandoc -f markdown` and requires the Pandoc result to match the model in visible text and in italic, bold, underline, strike, flush, verse, break, marker, anchor and placeholder structure. (parent FR-07) | Must |
| FR-59 | The CI checks job installs Pandoc 3.15 from a pinned, checksum-verified source and the conformance test fails in CI when Pandoc is missing or of another version. (parent FR-07) | Must |
| FR-60 | When Pandoc is absent outside CI, the conformance test returns early with an explicit message naming the missing tool and is not counted as ignored. (parent FR-07) | Must |
| FR-61 | The 25 golden books and 23 chapter goldens are regenerated for the ADR-15 grammar and layout, and none contains first-text syntax. (parent FR-06) | Must |
| FR-62 | MC-01 is re-evidenced on the exact candidate SHA by the property laws (model round trip and byte-exact source round trip) and the golden round trips. (parent FR-06) | Must |
| FR-63 | MC-02 is re-evidenced on the exact candidate SHA by the fault-injection matrix over every operation type and journal step. (parent FR-08) | Must |
| FR-64 | The GTK shell is adapted only at call sites for the new core API, with no change of behavior. (parent FR-10) | Must |
| FR-65 | The GTK smoke stages a pending intent through a core `fixture` helper and holds no hand-written intent TOML. (parent FR-08) | Should |
| FR-66 | The single-chapter GUI save still refuses a chapter that is not plain prose, including one with bold or a section break. (parent FR-07) | Must |
| FR-67 | `docs/SPECIFICATION.md` §14.1 and §14.2, `docs/FILE-FORMAT.md`, `docs/references/pandoc.md` and the `DEVELOPMENT.md` checkpoint describe the reworked grammar, layout and contract changes in the same commits as the code. (parent FR-06) | Must |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Reliability | No word is lost under interruption, external change, damaged item files or unsupported content (parent NFR-03; vision P2, D1). | Fault injection passes for 100 % of (operation type, journal step) pairs including item-file operations; 0 words lost in the conflict, damaged-item and round-trip tests; 0 silent drops of unsupported content. |
| NFR-02 | Verifiability | Round-trip laws are proven by repeatable tests retargeted to the ADR-15 grammar (MC-01). | Seeded generator with a fixed seed runs at least 10,000 cases per law (model round trip, byte-exact source round trip); exhaustive enumeration of all strings of length up to 4 over at least 20 hostile characters, including `{`, `}`, `+`, `.` and `-`; at least 1 golden per typed node kind and per preserved foreign syntax; every node kind generated at least once (non-vacuity check); whole property suite under 60 s on CI. |
| NFR-03 | Conformance | Everything Stesura writes is valid for Pandoc 3.15 and read back as the model says. | Oracle test covers 100 % of golden chapters and item-file bodies and at least 1,000 seeded generated paragraphs [ASSUMED]; 0 mismatches; oracle test duration at most 120 s on the CI runner [ASSUMED]. |
| NFR-04 | CI integrity | The Pandoc test cannot be skipped in CI and does not weaken the counted-test gate. | Ignored tests = 0; the counted core test floor is raised to the measured post-rework count and never lowered; the CI log of the exact-SHA run shows the oracle test executed (not skipped) on Pandoc 3.15. |
| NFR-05 | Performance | Parse plus serialise stays as cheap as after the first M4 text so M5 can build on it. | Parse plus serialise of the synthetic 150,000-word, 100-chapter fixture in at most 500 ms on the release profile; memory of one model clone at most 1.5 times the pre-M4 `String` representation; hardware and results recorded in `DEVELOPMENT.md`. |
| NFR-06 | Maintainability | TDD, module ownership and complexity rules of AGENTS.md section 2 (parent NFR-07). | `cargo test --locked --workspace`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 on the candidate commit; no source file above 500 aggregate cyclomatic complexity (or the limitation is disclosed when no tool exists); the attribute scanner, the item-file codec and the TOML-document handling each have their own source file; `storage.rs` is at most 1,333 lines (not larger than at the start) [ASSUMED]. |
| NFR-07 | Test integrity | Existing assertions are not weakened (AGENTS.md section 2). | Every pre-rework test is kept, retargeted with an equal or stronger assertion, or deleted with a listed reason in the checkpoint; the 431 baseline tests are accounted for one by one. |
| NFR-08 | Dependencies | Offline, audited builds (parent NFR-08, NFR-09). | Exactly 1 new direct dependency (`toml_edit` 0.22.27, the version already locked) and 0 new package entries in `Cargo.lock`; `cargo deny --locked check advisories bans licenses sources` exits 0; `python3 tests/test_flatpak.py` and `tests/test_features.py` exit 0. |
| NFR-09 | Error hygiene | Typed errors carry no paths or parser text (parent FR-02). | Every new `Error`, `DamageReason` or report variant has 0 `String` or `PathBuf` payload fields; a test asserts that each message contains no path separator. |
| NFR-10 | Portability | The core stays GTK-free (parent FR-01). | `cargo build --locked -p stesura-core --no-default-features` exits 0 and `cargo tree -p stesura-core --no-default-features` lists 0 GTK, GIO, GLib or Adwaita packages. |
| NFR-11 | Localization | Any user string that changes is translated (parent NFR-06). | `python3 tests/test_catalogs.py` exits 0; the Italian smoke exits 0; 0 hardcoded user-visible strings added; the catalogs change only if a `DamageReason`, `Error` or `RecoveryOutcome` variant changes. |
| NFR-12 | Documentation | Public APIs are documented (AGENTS.md section 2.1). | 100 % of new public items carry Rustdoc, with `# Errors` where fallible; `cargo doc --no-deps -p stesura-core` reports 0 new warnings against the 18 recorded at the first M4 checkpoint. |
| NFR-13 | Process and authority | Work is published only with the owner's authorization (AGENTS.md section 4). | 0 pushes, 0 pull requests and 0 workflow dispatches before the owner authorizes them; all commits are on the worktree branch `/home/stesura-dev/stesura-m4rework` created from `origin/main` at 467ab0a; the final report states which gates were executed locally and which are pending on CI. |
| NFR-14 | Data hygiene | Fixtures are synthetic (AGENTS.md section 2). | 100 % of fixtures and generated corpora are synthetic, deterministic and seeded; 0 real manuscripts or personal data in the repository. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

The rework sits entirely in the GTK-free core crate (`crates/stesura-core`), plus call-site adaptations in the shell, one CI step and the documents FR-67 names. Code lives in the worktree `/home/stesura-dev/stesura-m4rework` on branch `feature/m4-rework-adr15`, created from `origin/main` at 467ab0a. No other milestone branch is in flight: the only other worktree is `docs/book-file-format`, already merged as 467ab0a. So no rebase rule is needed beyond NFR-13's re-read of HEAD before each commit.

The architecture decisions below are numbered **MR-01** to **MR-22** (M4 rework decisions, a separate series from the parent decisions D-01 to D-08). They resolve the open questions of §8, as marked there, where ADR-15 is silent. None of them changes an ADR-15 decision.

### 4.0 Wave structure and the shared compile unit (MR-01, resolves OQ-26)

The three waves are ordered commit sequences on the one branch. **Every commit builds the whole workspace and passes the local gates of AGENTS.md §5** (NFR-06). The wave boundary follows the data, not the module: whoever removes a type also adapts every caller of that type in the same commit.

| Wave | Commits (in order) | Owns | Leaves working for the next wave |
|---|---|---|---|
| **(a) codec and document model** | **a1** Pandoc oracle harness, Lua structure writer, pinned CI install step, pin contract test, samples only for constructs that already conform. **a2** Additive codec: `Mark::Strong` and `***x***`, `markdown/attributes.rs`, typed generic span, escape table additions found by the oracle. **a3** *Ripple commit*: the placeholder reminder moves into `Inline::Placeholder`, and `PlaceholderRecord`, `annotations.toml`, `BookFile::Annotations`, `read_placeholders`, the annotations functions of `sidecar.rs` and the annotations writes of `text_save.rs` are removed end to end; `SceneId`/`SceneBreak` become `SectionId`/`SectionBreak(SectionMark)` with `Body::first_section` in every caller (storage, journal, manuscript, session, tests); `markdown/demote.rs` replaces the duplicated demotion walks. **a4** `Block::Verse` replaces `ParagraphStyle::Poetry`. **a5** `document/section_identity.rs` (pure), the chapter goldens regenerated, `properties.rs` laws and non-vacuity list retargeted, `HOSTILE_ALPHABET` extended, oracle extended to every typed kind. | FR-01 to FR-25 (FR-12 and FR-13 pure half), FR-58 to FR-61 for chapters | Notes and Darlings still go through `notes/index.toml` and `darlings/index.toml` (unchanged code, untouched by a3). Split and merge are adapted mechanically and keep their current observable results on chapters without markers. |
| **(b) storage layout and manifest** | **b1** `toml_edit` direct dependency; `storage/toml_doc.rs` (one version gate, unknown-key count); `Manifest` read without `deny_unknown_fields` and rewritten from its baseline text, with the strict check removed **in the same commit** (ADR-15 item 1); deleted-chapter archive keeps the chapter entry verbatim. **b2** `storage/item_file.rs`, `storage/item_headers.rs`, `storage/items.rs`, `storage/load_report.rs`; `BookFile::Section` added; `NotesIndex`, `DarlingsIndex` and `sidecar.rs` removed with every caller (text_save, retained, record, tests); `BookDir` directory baseline; `OpenedBook.markdown` mirror removed; per-item failure policy. **b3** Section identity wired into the text save (FR-09, FR-12, FR-13), with the section-file copy. **b4** `Error::InvalidSidecar` renamed `InvalidItem`, shell `error_text.rs`, catalogs, book goldens regenerated, `storage.rs` tests moved to `storage/tests.rs`. | FR-26 to FR-43, FR-61 for books | Every item write is a `FileWrite` (create `before: None`, remove `after: None`) that the existing replay already applies. |
| **(c) journal and recovery** | **c1** Validation rules of `record.rs` for item writes, and `state_after` rebuilds item records. **c2** `replay.rs`: a non-regular or non-UTF-8 destination is diverged, and a divergence found mid-publish ends in keep-both. **c3** Section-aware split and merge (MR-20). **c4** Fault points and fault-matrix rows for item operations, with the completeness check. **c5** `storage/fixture.rs` and the shell smoke staged through it (FR-65, MR-21), droppable as a Should. | FR-44 to FR-57, FR-65 | — |
| **close** | Final local gate run on a clean tree, MC-01 and MC-02 evidence with the SHA, raised test floor, `DEVELOPMENT.md` checkpoint. | FR-62, FR-63, FR-67 | Pushing, the PR, exact-SHA CI and the Flatpak dispatch wait for the owner (NFR-13). |

Documents (FR-67) change in the commit that changes the matching contract: the grammar in a2 to a5, the layout in b2, the journal in c1 to c3.

### 4.1 Components involved

<!-- CANON NOTE: the only UI-facing components are canon §6.6 Bookshelf and §6.8 Feedback; both keep their current surfaces (see §6.1 EC-37). -->

| Component | New / Existing | Role in this feature | Wave |
|-----------|---------------|----------------------|------|
| `document/model.rs` | Existing | `Mark::Strong`; `Inline::Span` with `SpanAttributes`; `Inline::Placeholder { id, reminder }`; `SectionId` and `SectionMark` on `Body::first_section` and `Block::SectionBreak`; `Block::Verse`; `ParagraphStyle::Poetry` removed; duplicate section ids allowed in a body | a |
| `document/records.rs` | Existing | `Note { order }` and `NoteTarget::Section`; `Darling { order, origin: { chapter, section, before, after } }`; `SectionNote`; `PlaceholderRecord` removed | a3, b2 |
| `document/book.rs` | Existing | `BookDocument::new/assemble(chapters, notes, darlings, sections)`; `sections()`, `set_sections()`, `section_issues()`; in-text uniqueness over chapters only (MR-07) | a3, b2 |
| `document/section_identity.rs` | **New** | Pure job: for one changed chapter, give every unmarked section of a chapter with a break, and every later duplicate, a fresh `SectionId`, and return the assignments (MR-08) | a5 |
| `document/edit.rs`, `document/offsets.rs` | Existing | A `Mark | Span` stack element replaces the `Mark` stack; verse lines as leaves; markers have zero width; the empty-verse-line refusal (MR-03) | a |
| `markdown/attributes.rs` | **New** | Tokenises and classifies `{...}`: underline, flush, anchor, placeholder, section marker, generic, or reserved (unknown) (MR-04) | a2 |
| `markdown/demote.rs` | **New** | The one demotion walk: a duplicate anchor or placeholder becomes an unknown node with its canonical spelling, and every identifier in an item body is demoted (MR-07). It replaces `parse.rs::keep_first_identifiers` and `book.rs::demote_*` | a3 |
| `markdown/{inline,parse,serialise,escape,canonical}.rs` | Existing | Delimiter runs for `**` and `***`, section rules, verse stanzas, one spelling function per node in `serialise.rs` (`pub(crate)`) that the parser and `demote.rs` call, oracle-driven escape rules (MR-22) | a |
| `markdown/pandoc_oracle.rs` (`#[cfg(test)]`) and `crates/stesura-core/tests/pandoc/structure.lua` | **New** | The conformance test of FR-58 to FR-60 (MR-14) | a1, then each commit |
| `storage/toml_doc.rs` | **New** | The single TOML version gate (replaces the three `VersionProbe` copies) and the unknown-key count over a `toml_edit::DocumentMut` | b1 |
| `storage/manifest.rs`, `storage/metadata_change.rs` | Existing | Typed `Manifest` stays the value view (`Eq`); rewrite edits the baseline document, so unknown keys, comments and order survive | b1 |
| `storage/item_file.rs` | **New** | The `+++` header and body codec of one item file (split and join) | b2 |
| `storage/item_headers.rs` | **New** | Header keys per kind (MR-15), read through `toml_doc` and rewritten from the baseline header text | b2 |
| `storage/items.rs` | **New** | Enumerates `sections/`, `notes/` and `darlings/`, reads each item once, records the directory baseline, applies the per-item failure policy (MR-10) | b2 |
| `storage/load_report.rs` | **New** | `LoadReport` and its fieldless or UUID-only entry types (MR-09) | b2 |
| `storage/sidecar.rs` | **Removed** | Its annotations part goes in a3, the rest in b2 | a3, b2 |
| `storage/book_file.rs`, `storage/baseline.rs` | Existing | `BookFile::{Manifest, Chapter, DeletedChapter, Section, Note, Darling}`; new `BookDir`; `Baseline` records file states and directory name sets (MR-11) | b2 |
| `storage.rs` | Existing | `load` and `create` split into `read_manifest`, `read_chapters` and `items::read`; mirror removed; `OpenedBook::{load_report, section_reassignments}`; tests moved to `storage/tests.rs` so the file stays at or below 1,333 lines (NFR-06) | b |
| `storage/journal.rs` + `journal/{text_save,record,replay,retained,deletion,merge_change,append,fault,fault_matrix}.rs` | Existing | Item writes in `Document` intents, `state_after` rebuilding items, keep-both fixes, section-aware split and merge, fault-matrix rows; stale `#[allow(dead_code)]` removed | a3 (mechanical), b, c |
| `storage/fixture.rs` (feature `fixture`) | **New** | Stages a real pending intent for the shell smoke (MR-21) | c5 |
| `error.rs` | Existing | `InvalidSidecar` renamed `InvalidItem`; `InvalidBook` text without "version 1" (MR-17) | b4 |
| `editing_session.rs`, `manuscript.rs` | Existing | `persist_text` records the persisted manuscript as `after` (MR-08); no public signature changes | b3 |
| `testing.rs` | Existing | `HOSTILE_ALPHABET` gains `{`, `}`, `+`, `.`, `-`, `^`, `$`, `@`, `%` | a5 |
| Shell: `src/ui/error_text.rs`, `src/ui/smoke/{failure,recovery}.rs`, `po/` | Existing | One msgid for `InvalidItem`; smoke staging through the fixture helper; no behavior change. Canon **Bookshelf** (§6.6) rows and the current **Feedback** (§6.8) status surface are kept as they are | b4, c5 |
| CI `.github/workflows/application.yml`, `tests/test_packaging.py` | Existing | Pandoc 3.15 install step pinned to the Containerfile checksum; test floor raised; contract test that the two pins are equal | a1, close |
| `Cargo.toml` (workspace), `crates/stesura-core/Cargo.toml` | Existing | `toml_edit = "0.22.27"` with default features (parse, display). These are already enabled through `toml` 0.8, so `Cargo.lock` gains no package (NFR-08) | b1 |

### 4.2 Component interactions

Module dependencies after the rework. Arrows point from user to provider. The core never depends on the shell, and `document` never depends on `storage`.

```mermaid
flowchart LR
    subgraph shell["stesura (GTK shell)"]
        UI["ui: library_view, editor_view, error_text, library_text"]
        SMOKE["ui/smoke"]
    end
    subgraph core["stesura-core (GTK-free)"]
        SES["editing_session"]
        MAN["manuscript"]
        LIB["storage: Library, OpenedBook"]
        ITEMS["storage/items + item_file + item_headers"]
        TOML["storage/toml_doc"]
        REP["storage/load_report"]
        JRN["storage/journal: record, replay, retained, text_save"]
        FIX["storage/fixture (feature fixture)"]
        DOC["document: model, book, records, edit, offsets"]
        SID["document/section_identity"]
        MD["markdown: parse, inline, attributes, demote, serialise, escape"]
    end
    ORA["markdown/pandoc_oracle (test) + structure.lua"]
    PANDOC["pandoc 3.15 (CI, dev image)"]
    UI --> LIB
    SMOKE --> LIB
    SMOKE --> FIX
    SES --> MAN
    SES --> LIB
    MAN --> DOC
    LIB --> ITEMS
    LIB --> JRN
    LIB --> REP
    LIB --> MD
    ITEMS --> TOML
    ITEMS --> MD
    JRN --> SID
    JRN --> MD
    FIX --> JRN
    SID --> DOC
    MD --> DOC
    ORA --> MD
    ORA --> PANDOC
```

Load with the per-item failure policy (FR-38 to FR-40, FR-28):

```mermaid
sequenceDiagram
    participant C as Caller (shell or session)
    participant L as Library::load
    participant B as BookFile and BookDir
    participant T as toml_doc
    participant I as storage/items
    participant M as markdown
    participant D as BookDocument::assemble
    C->>L: load(book id)
    L->>L: take book lock, refuse if an intent is pending
    L->>B: read book.toml once
    B-->>L: text, recorded in Baseline
    L->>T: version gate and unknown-key count
    T-->>L: Manifest value view, UnknownKeys entry if count is not zero
    loop each chapter in manifest order
        L->>B: read manuscript chapter file once
        L->>M: parse_chapter (total, never fails)
    end
    L->>I: read item folders sections, notes, darlings
    I->>B: list names, record the name set in Baseline
    loop each canonical item name
        I->>B: read item file once
        I->>T: split +++ header, gate version, count unknown keys
        alt header valid
            I->>M: parse_item_body (identifiers demoted)
        else damaged
            I-->>I: DamagedItem in report, bytes recorded, item not built
        end
    end
    I-->>L: notes, darlings, section notes, report entries
    L->>D: assemble chapters and items
    D-->>L: document, duplicate and orphan sections
    L-->>C: OpenedBook with load_report
```

Text save of an edited chapter with section identity, then recovery (FR-09, FR-12, FR-44, FR-51 to FR-53):

```mermaid
sequenceDiagram
    participant S as EditingSession
    participant L as Library::save_manuscript
    participant X as journal/text_save
    participant Y as document/section_identity
    participant A as apply_intent
    participant R as journal/replay
    S->>L: save_manuscript(book, after)
    L->>X: build intent for changed chapters
    X->>Y: assign(document, chapter, conflict copy present)
    Y-->>X: new body and SectionAssignment list
    X->>X: chapter rewrite plus a section file copy per reassigned duplicate
    X-->>A: Document intent, writes in order, manifest never
    A->>A: lock, verify Baseline files and folders, validate
    A->>R: stage intent durably, then publish each write
    alt every destination holds before or after
        R-->>A: Replayed
    else a destination diverged before or during publish
        R->>R: reclassify, keep on-disk files, retain intended bytes in conflicts dir
        R-->>A: KeptBoth with count
    end
    A->>A: clear intent, refresh OpenedBook from the intent writes
    A-->>L: Ok
    L-->>S: Ok, OpenedBook reports section_reassignments
    S->>S: record Text action with before and persisted after
```

### 4.3 Data flow

1. **Read.** `Library::load` reads every file it depends on exactly once and records each in `Baseline`: its text, its raw bytes when it is not UTF-8, or "not a regular file". It also records the name set of `manuscript/`, `sections/`, `notes/` and `darlings/` (MR-11). `book.toml` and item headers go through `toml_doc`. A wrong version refuses the book (`book.toml`) or makes the item damaged (item header), before anything is written. Unknown keys are counted, never refused (FR-28). Chapter bodies go through `parse_chapter` and item bodies through `parse_item_body`, both total.
2. **Assemble.** `BookDocument::assemble` demotes later duplicate anchors and placeholders across chapters, as today. It keeps duplicate section identifiers typed (FR-11) and returns them, with orphan section notes, through `section_issues()`, which feed `LoadReport`.
3. **Edit.** Text edits go through `Manuscript::replace` / `ChapterDocument::replace` over visible text. Offsets count one U+FFFC per section break, anchor, placeholder and unknown block, and nothing for markers, marks, span attributes or reminder text (FR-22, FR-23). Every result passes `canonical_block`, so an edit cannot create a typed state whose bytes would read back differently (FR-21, MR-03).
4. **Write.** `save_manuscript` / `save_document` build one intent. `section_identity::assign` runs on each changed chapter. Writes are ordered: chapters, then section files, notes and Darlings (creations and rewrites before removals), and the manifest last when present (FR-44). `apply_intent` verifies the baseline (files and folder name sets) under the book lock before staging (FR-38, FR-56). It then stages the intent durably, publishes, clears it, and only then refreshes `OpenedBook` from the intent's after texts, items included (wave c1).
5. **Recover.** `recover_pending` classifies each write as applied, pending or diverged. A non-regular, symlinked or non-UTF-8 destination is diverged (FR-52). Any divergence, found before publishing or between two publishes, ends in keep-both: on-disk files stay, intended bytes go to `conflicts/<intent-uuid>/` with `record.toml` last, the intent is cleared, and the result is `KeptBoth { retained }` (FR-51, FR-53).
6. **List.** `Library::list` is unchanged: manifest and intent metadata only. Item damage never reaches the listing, because it is not book damage (MR-10).

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

Stesura has no network API. The contracts here are the core's Rust API (the shell and M5 consume it), the on-disk format (a public contract, ADR-15) and the journal wire format (private, version 2). `~` marks a change that breaks existing callers, `-` a removal, `+` an addition. Every break is accepted under the parent decision D-08 and ADR-15 item 10, and none needs compatibility code.

### 5.1 New or changed API (contract first)

#### 5.1.1 Document model (`document`, crate-private module; types reachable through `OpenedBook::document()` and `Manuscript`)

```rust
// identifiers: SceneId is renamed; AnchorId, PlaceholderId, NoteId, DarlingId unchanged
~ pub struct SectionId(Uuid);                       // was SceneId

pub enum SectionMark { Unmarked, Marked(SectionId) }  // + (MR-06)

~ pub enum Mark { Emphasis, Strong, Underline, Strike }  // + Strong; stays Copy (MR-02)

+ pub struct SpanAttributes(String);                 // validated bytes between { and }, verbatim (MR-04)
+ impl SpanAttributes { pub fn as_str(&self) -> &str; pub(crate) fn new(raw: String) -> Option<Self>; }

~ pub enum Inline {
      Text(String),
      Marked(Mark, Vec<Inline>),
  +   Span(SpanAttributes, Vec<Inline>),            // editable inner text (FR-18)
  ~   Placeholder { id: PlaceholderId, reminder: String },  // was Placeholder(PlaceholderId) (FR-15, MR-05)
      Anchor(AnchorId),
      Unknown(UnknownInline),
  }

~ pub enum ParagraphStyle { Body, Flush }            // - Poetry (MR-03)

+ pub struct Verse { lines: Vec<Vec<Inline>> }       // one stanza, at least one line (FR-04)
+ impl Verse {
      /// # Errors
      /// InvalidDocument: no line, or an empty line, or a line whose visible text starts
      /// with a space or tab. UnsupportedText, as for Paragraph.
      pub fn new(lines: Vec<Vec<Inline>>) -> Result<Self>;
      pub fn lines(&self) -> &[Vec<Inline>];
  }

~ pub enum Block {
      Paragraph(Paragraph),
  +   Verse(Verse),
  ~   SectionBreak(SectionMark),                    // was SceneBreak(SceneId); one U+FFFC
      Unknown(UnknownBlock),
  }

~ impl Body {
      /// # Errors
      /// InvalidDocument: no block while first_section is Unmarked; Newline after a final
      ///   empty body paragraph. DuplicateIdentifier: an AnchorId or PlaceholderId twice.
      ///   A SectionId may repeat (FR-11).
  ~   pub fn new(first_section: SectionMark, blocks: Vec<Block>, ending: LineEnding) -> Result<Self>;
  +   pub fn first_section(&self) -> SectionMark;
  +   pub fn sections(&self) -> impl Iterator<Item = SectionMark> + '_;  // first, then each break
      // unchanged: blocks, ending, visible_text, offsets, replace, split, merged
  ~   pub fn is_plain_prose(&self) -> bool;  // also false for a Marked first section, a break,
                                             // a verse block, a span or a placeholder (FR-66)
  }

~ pub struct Paragraph;  // Paragraph::new also refuses:
                         //   - Emphasis whose only child is Strong (collides with ***x***)
                         //   - a Span nested in a Span at any depth
                         //   - a Placeholder reminder holding LF, CR, NUL or U+FFFC (UnsupportedText)
```

```rust
// document/records.rs
~ pub enum NoteTarget { Book, Chapter(Uuid), Section(SectionId), Anchor(AnchorId) }   // + Section
~ pub struct Note { pub id: NoteId, pub target: NoteTarget, pub order: i64, pub body: Body }  // + order
~ pub struct DarlingOrigin { pub chapter: Uuid, pub section: Option<SectionId>,
                             pub before: String, pub after: String }                 // - anchor, + section, before, after
~ pub struct Darling { pub id: DarlingId, pub origin: Option<DarlingOrigin>, pub order: i64, pub body: Body }
+ pub struct SectionNote { pub id: SectionId, pub card: Body }    // body of sections/<uuid>.md
- pub struct PlaceholderRecord                                     // removed (FR-25)

// document/book.rs
~ impl BookDocument {
  ~   /// # Errors
      /// InvalidBook: no chapter, or a repeated chapter id.
      /// DuplicateIdentifier: a repeated NoteId, DarlingId or SectionNote id, or an anchor
      ///   or placeholder id twice across chapters.
      /// InvalidDocument: an item body holding a typed anchor, placeholder or Marked section.
      pub fn new(chapters: Vec<ChapterDocument>, notes: Vec<Note>, darlings: Vec<Darling>,
                 sections: Vec<SectionNote>) -> Result<Self>;
  ~   pub(crate) fn assemble(/* same four parts */) -> Result<Self>;  // demotes, never fails on text
  -   pub fn placeholders(&self); pub fn set_placeholders(..);
  +   pub fn sections(&self) -> &[SectionNote];
  +   /// # Errors  as new()
  +   pub fn set_sections(&mut self, sections: Vec<SectionNote>) -> Result<()>;
  +   pub fn section_issues(&self) -> SectionIssues;
      // notes() and darlings() return (order, id) order
  }
+ pub struct SectionIssues {
      pub duplicates: Vec<DuplicateSection>,   // later boundaries, manuscript order
      pub orphans: Vec<SectionId>,             // SectionNote with no marker in any chapter (FR-37)
  }
+ pub struct DuplicateSection { pub id: SectionId, pub chapter: Uuid, pub boundary: usize }
  // boundary: 0 = first section of that chapter, n = after the n-th break

// document/section_identity.rs (pub(crate))
+ pub(crate) struct SectionAssignment { pub new: SectionId, pub copied_from: Option<SectionId> }
+ /// Gives a fresh SectionId to every Unmarked section of the chapter when it holds at
+ /// least one break, and to every later duplicate (book order) unless defer_duplicates.
+ /// A sole section without a marker stays Unmarked. Pure: the ids come from next_id.
+ pub(crate) fn assign(book: &BookDocument, chapter: Uuid, body: Body, defer_duplicates: bool,
                       next_id: &mut dyn FnMut() -> SectionId) -> (Body, Vec<SectionAssignment>);
```

#### 5.1.2 Codec (`markdown`, public)

```rust
pub fn parse_body(source: &str) -> Body;                         // unchanged signature, total
pub fn parse_chapter(id: Uuid, title: Option<String>, source: &str) -> ChapterDocument;  // unchanged
pub fn serialise_body(body: &Body) -> String;                    // unchanged
pub fn serialise_chapter(chapter: &ChapterDocument) -> String;   // unchanged
+ pub(crate) fn parse_item_body(source: &str) -> Body;           // identifiers demoted (MR-07)
  pub(crate) fn canonical_block(..);                             // accepts Verse and SectionBreak
```

Laws (FR-19, FR-20, MC-01): `serialise_body(&parse_body(s)) == s` for every UTF-8 `s`. For every valid model `b` the generator can build, `parse_body(&serialise_body(&b)) == b`. The same two laws hold for `parse_item_body` over bodies without identifiers.

#### 5.1.3 Storage (`storage`, public)

```rust
// Library: every public signature is unchanged (open, create, list, load, save, save_chapter,
// save_document, save_manuscript, append_chapter, set_chapter_title, move_chapter,
// split_chapter, merge_chapters, delete_chapter, restore_deleted_chapter,
// has_pending_save, recover_pending, retained_copies, read_retained, library_state,
// save_library_state). The changes are in their documented errors:
//   load:          a damaged item no longer fails it (FR-40); UnsupportedVersion and
//                  InvalidBook only for book.toml and chapter files.
//   save_document: InvalidItem when a write targets a damaged item or a folder that is
//                  not a real directory (FR-41); ExternalChange when an item folder's name
//                  set or any recorded file changed (FR-38).
//   retained_copies, read_retained: CorruptJournal (was InvalidSidecar) for a damaged record.

~ pub struct OpenedBook {
      pub manifest: Manifest,        // unchanged field and type (Eq value view)
  -   markdown: Vec<String>,         // mirror removed
      document: BookDocument,
      baseline: Baseline,
  +   report: LoadReport,
  +   reassignments: Vec<SectionReassignment>,
  }
+ impl OpenedBook {
      pub fn load_report(&self) -> &LoadReport;
      /// Reassignments made by the latest successful write through this handle;
      /// replaced by every later write (FR-12).
      pub fn section_reassignments(&self) -> &[SectionReassignment];
      // unchanged: document(), prose(), chapter_prose() (now from document, not the mirror)
  }

// storage/load_report.rs (re-exported from storage). Uuid and fieldless enums only (NFR-09).
+ pub struct LoadReport {
      pub unknown_keys: Vec<UnknownKeys>,
      pub damaged_items: Vec<DamagedItem>,
      pub unreadable_folders: Vec<ItemKind>,
      pub duplicate_sections: Vec<ReportedDuplicate>,
      pub orphan_sections: Vec<Uuid>,
      pub chapters_with_sync_copy: Vec<Uuid>,   // duplicate reassignment waits (FR-13)
  }
+ pub enum ItemKind { Section, Note, Darling }
+ pub enum TomlSource { Manifest, Item(ItemKind, Uuid) }
+ pub struct UnknownKeys { pub source: TomlSource, pub count: usize }
+ pub struct DamagedItem { pub kind: ItemKind, pub id: Uuid, pub reason: ItemDamage }
+ pub enum ItemDamage { NotRegular, NotUtf8, MissingHeader, InvalidHeader, UnsupportedVersion }
+ pub struct ReportedDuplicate { pub section: Uuid, pub chapter: Uuid, pub boundary: usize }
+ pub struct SectionReassignment { pub chapter: Uuid, pub from: Uuid, pub to: Uuid, pub data_copied: bool }

// unchanged and still exhaustive in the shell: LibraryListing, ListedBook, BookState,
// DamagedBook, DamageReason (4 variants), RecoveryOutcome { NothingPending, Replayed,
// KeptBoth { retained: usize } }, RetainedCopy, Manifest, Book, Chapter, ChapterKind, BookFormat.

// storage/fixture.rs, only with feature "fixture" (MR-21)
+ pub fn stage_pending_text_save(library: &Library, book: &OpenedBook, chapter: Uuid,
                                 after_prose: &str) -> Result<()>;
  // builds the intent with the real builder and stops after it is durable, as a fault at
  // the first publish step would. Errors: those of save_document before publishing.
```

#### 5.1.4 Errors (`Error`, fieldless and path-free, MR-17)

| Variant | Change | Producers after the rework | Shell text (`error_text.rs`) |
|---|---|---|---|
| `InvalidSidecar` → **`InvalidItem`** | `~` rename, breaking | A mutation that targets a damaged item file or an item folder that is not a real directory | New msgid: "A note, Darling or section file of this book is damaged. It was kept unchanged and nothing was changed." (Italian added; catalogs regenerated, NFR-11) |
| `CorruptJournal` | gains producers | Plus a damaged `conflicts/*/record.toml` (was `InvalidSidecar`) | Unchanged |
| `InvalidBook` | Display text fixed | `book.toml` invalid at version 2, a chapter file not regular | Unchanged (the core Display text loses "version 1") |
| `UnsupportedText` | unchanged set | CR, NUL, U+FFFC in text; plus LF in a placeholder reminder | Unchanged |
| `ProtectedContent` | more producers | Also an edit that would leave an empty or space-led verse line, or a mark shape the parser would not read back (MR-02, MR-03) | Unchanged |
| `DuplicateIdentifier` | narrower | No longer for a repeated `SectionId` | Unchanged |

No `DamageReason` or `RecoveryOutcome` variant changes. So `library_text.rs`, its tests and its strings are untouched, and only the one `InvalidItem` msgid changes in `po/`.

#### 5.1.5 CI and test contract

- **Pandoc install step** in the `checks` job of `application.yml`, before "Core tests (counted)". It downloads `https://github.com/jgm/pandoc/releases/download/3.15/pandoc-3.15-linux-amd64.tar.gz`, checks `sha256 b1b952cf00581713d9141f571b1855bc40fc766061ea97e51bba6f48efa0ddac` (the value in `container/Containerfile`), installs the static binary on the path and prints `pandoc --version`. No apt Pandoc. `tests/test_packaging.py` gains a contract test: the workflow and the Containerfile name the same version and checksum (FR-59).
- **Oracle test** `markdown::pandoc_oracle::tests` (MR-14). With `CI` set and non-empty, a missing `pandoc` or a version other than 3.15 fails with a message naming Pandoc. With `CI` unset and no `pandoc`, it prints "pandoc 3.15 not found: conformance check not performed" and returns, counted as passed, never `#[ignore]` (FR-60). A local Pandoc of another version fails.
- **Test floor**: the counted floor in `application.yml` is raised in the close commit to the measured post-rework count (NFR-04).

### 5.2 Data model changes

#### 5.2.1 On-disk layout of a book (format version 2, public)

```
books/<book-uuid>/
  book.toml                         ~ toml_edit, unknown keys kept and counted, schema_version = 2
  manuscript/<chapter-uuid>.md      ~ ADR-15 dialect (bold, markers, stanzas, inline placeholders)
+ sections/<section-uuid>.md        + header: schema_version = 2 (+ any keys); body: card note
~ notes/<note-uuid>.md              ~ now a full item file: header (schema_version, order, target); body
~ darlings/<darling-uuid>.md        ~ now a full item file: header (schema_version, order, [origin]); body
  .deleted-<chapter-uuid>.toml      ~ the chapter entry is kept verbatim (unknown keys survive restore)
  conflicts/<intent-uuid>/          unchanged (retained copies, record.toml last)
  .pending-save.toml, .write-lock   unchanged names (private)
- annotations.toml                  - never read, never written (FR-35)
- notes/index.toml                  - never read, never written
- darlings/index.toml               - never read, never written
  loose/                            never read, modified or deleted; no code names it (FR-36)
```

#### 5.2.2 Chapter grammar (canonical spellings; anything else is unknown, FR-19)

| Node | Canonical bytes | Model | Width in offsets |
|---|---|---|---|
| Paragraph | one line, blocks separated by one blank line | `Paragraph(Body)` | its text |
| Flush paragraph | `[text]{.flush}` around the whole paragraph | `Paragraph(Flush)` | its text |
| Italic, bold, bold+italic | `*x*`, `**x**`, `***x***` = `Strong(Emphasis(x))` | `Marked` | 0 for the marks |
| Underline, strike | `[x]{.underline}`, `~~x~~` | `Marked` | 0 |
| Generic span | `[x]{attrs}`, attrs verbatim (MR-04) | `Span` | 0 |
| Verse stanza | consecutive lines, each `\| ` plus non-empty text not starting with a space | `Verse` | lines joined by LF |
| Section break | `***` alone; with a marker: `***`, blank line, `[]{#s-<uuid>}` | `SectionBreak(mark)` | 1 U+FFFC |
| First-section marker | `[]{#s-<uuid>}` as the first block | `Body::first_section` | 0 |
| Note anchor | `[]{#a-<uuid>}` | `Anchor` | 1 U+FFFC |
| Placeholder | `[reminder]{#p-<uuid> .placeholder}`, reminder escaped like prose, may be empty | `Placeholder` | 1 U+FFFC; reminder 0 |
| Unknown block or inline | raw bytes | `Unknown` | block 1 U+FFFC; inline its raw text, read-only |

UUIDs are lowercase and hyphenated. `#s-`, `#a-`, `#p-` with an uppercase or malformed UUID are unknown. An empty section is a marker followed directly by a break or by the end of the body (FR-10).

#### 5.2.3 Item file grammar (FR-30)

```
item-file = "+++" LF header "+++" LF [ LF body ]     ; LF only; first closing fence wins
header    = TOML text with schema_version = 2
body      = ADR-15 dialect, read with parse_item_body
written   = "+++" LF header "+++" LF LF body         ; header ends with LF
```

Fixed header keys now (MR-15, resolves OQ-14). Any other key is preserved and counted as unknown.

| Kind | Keys | Notes |
|---|---|---|
| `sections/` | `schema_version` | Section data keys are fixed by their features (M7). The section id is the file name only (FR-31) |
| `notes/` | `schema_version`, `order` (integer), `target` (inline table: `{ kind = "book" }`, `{ kind = "chapter", id = "<uuid>" }`, `{ kind = "section", id = "<uuid>" }`, `{ kind = "anchor", id = "<uuid>" }`) | Listed by `(order, uuid)` (FR-32) |
| `darlings/` | `schema_version`, `order` (integer), optional `[origin]` with `chapter`, optional `section`, `before`, `after` (strings of nearby words) | No mark in the chapter (FR-33) |

#### 5.2.4 Journal wire format (private, `schema_version = 2`, strict)

```
Intent  .pending-save.toml  (deny_unknown_fields kept: a private machine record, MR-16)
  schema_version: 2
  id: uuid
~ operation: text | document | append | split | merge | delete | restore | metadata
             text     = chapter rewrites only
             document = chapter rewrites + item creates, rewrites, removes; never the manifest
  writes: [ { file, before?, after? } ]    ordered; manifest last when present
~ file.kind: manifest | chapter | deleted-chapter | section | note | darling
-            annotations | notes-index | darlings-index
Record  conflicts/<intent-uuid>/record.toml   unchanged shape; damage is CorruptJournal
```

#### 5.2.5 Migration

```
Library books: format version 2 (first text)  ->  format version 2 (ADR-15 revised)
~ chapter grammar, ~ notes/darlings layout, + sections/, - sidecar indexes, ~ journal kinds

Migration: none. A first-text development book either opens and reads its unknown
           constructs losslessly (the first-text break line becomes an unknown block), or
           its index files are ignored. Development libraries are discarded (parent D-08, ADR-15
           item 1). Irreversible by design; no real writing exists.
Backfill:  no
Downtime:  none. A pending first-text intent naming a removed kind is CorruptJournal: the
           file is kept and the book blocked (data-safe), never replayed.
```

### 5.3 Events / Messages

Not applicable: the core is synchronous and emits no events. The load report (§5.1.3) and `RecoveryOutcome` are return values.

### 5.4 Decisions where ADR-15 is silent

| ID | Decision | Resolves |
|---|---|---|
| **MR-01** | Waves are commit sequences. The wave that removes a type adapts every caller in the same commit; wave (a) owns the placeholder-record removal end to end, including `annotations.toml` in storage and journal (§4.0) | OQ-26 |
| **MR-02** | Marks: `Emphasis` and `Strong` may nest each other at any position, as Pandoc 3.15 reads them. Checked by hand on 2026-12-22: `**a *b***` is `Strong[a, Emph[b]]`, `*a **b***` is `Emph[a, Strong[b]]`, `***a* b**` is `Strong[Emph[a], b]`, `***a** b*` is `Emph[Strong[a], b]`, `***x***` is `Strong[Emph[x]]`. The one forbidden model state is `Emphasis` whose only child is `Strong`, so `***x***` has one model. The parser must type all five shapes and the oracle pins them. A shape the parser does not read back is refused at edit time by `canonical_block`. This refines the PM assumption, which typed only bold-outer nesting | OQ-02 |
| **MR-03** | Verse is `Block::Verse` and `Poetry` is removed. A bare `\|` line, `\| ` followed by nothing, or a line whose text starts with a space or tab makes the block unknown, as §7.3 FR-04 asserts. An edit that would create such a line is refused with `ProtectedContent`. Pandoc reads a bare `\|` as an empty line, so a later milestone may type it | OQ-04 |
| **MR-04** | Generic span: the attribute list is tokens separated by one space. A token is `.class`, `#id` or `key=value`, where the value is bare or double-quoted with no double quote, backslash, brace or LF inside. The list holds at most 256 bytes. Any token that starts with `#s-`, `#a-` or `#p-`, the class `.placeholder` outside the exact placeholder form, or `.underline` / `.flush` in a longer list makes the bracket unknown. A span may hold text, marks, anchors and placeholders. A span inside a span, at any depth, makes the outer bracket unknown. Marks may hold spans | OQ-05 |
| **MR-05** | The placeholder reminder is plain text, escaped like prose, with no marks. It may be empty. Resolving is `EditingSession::replace` over exactly its one U+FFFC, so no new API is added and Undo restores the bytes (FR-17) | OQ-03, OQ-18 |
| **MR-06** | Section identity is data: `Body::first_section` and `SectionBreak(SectionMark)`. Duplicates are not stored; `section_issues()` derives them, so model equality stays semantic and both laws hold. A body may have no block when its first section is marked (a marker-only chapter) | assessment C1, C2 |
| **MR-07** | Section ids are unique per book in manuscript order: the first keeps the id, and a duplicate across chapters is treated like one inside a chapter. Anchor and placeholder uniqueness spans chapters only. Item bodies are read with `parse_item_body`, which demotes every anchor, placeholder and marker to unknown, so they join no check | OQ-06 |
| **MR-08** | Identity assignment runs when a changed chapter is saved, inside the text-save builder (`section_identity::assign`). It never runs at load or on an unedited save. A reassigned duplicate whose old id has a section file gets a byte copy of that file under the new id, in the same intent. `EditingSession::persist_text` records `Manuscript::from_book` of the refreshed book as `after`, so Redo writes the same ids. A chapter with a sibling whose name starts with `<chapter-uuid>.sync-conflict-` in `manuscript/` defers duplicate reassignment (bare sections are still marked) | OQ-15, OQ-16 |
| **MR-09** | Notices reach callers as `OpenedBook::load_report()` and `section_reassignments()` (§5.1.3). They carry UUIDs and counts only, never key names or text, and the shell shows none | OQ-07 |
| **MR-10** | Per-item failure policy: a damaged item file (not regular, not UTF-8, no header, invalid header, other version) is listed in the report, recorded byte for byte in the baseline, never rewritten or deleted, and any write to it is `InvalidItem`. A folder that is not a real directory is `unreadable_folders` and refuses writes into it. A damaged `book.toml` still makes the book a damaged listing entry. Chapters cannot be damaged by content | OQ-08 |
| **MR-11** | Directory baseline: `BookDir::{Manuscript, Sections, Notes, Darlings}` records the sorted entry-name set, excluding names that start with `.tmp`. An absent folder is the empty set. Any difference at verify time is `ExternalChange`. After a write, the sets are updated from the intent's creates and removes | OQ-09 |
| **MR-12** | The history unit stays `Manuscript`. Item writes, including the section-file copy of MR-08, are not undone: Undo restores chapter bytes, and a copy left without a marker is an orphan (kept, listed). The limit is recorded in the checkpoint for M5 | OQ-10 |
| **MR-13** | `document` stays crate-private and `markdown` public. Report types use `Uuid`, so no document type needs exporting. The oracle is an in-crate test | OQ-11 |
| **MR-14** | The oracle runs `pandoc -f markdown -t <structure.lua>`. The Lua writer prints one line per block (kind, style, inline tree, span ids and classes) and the test renders the model in the same notation. Pandoc's `smart` extension is not markup: both sides fold ’ ‘ to ', “ ” to ", — to ---, – to --, … to ..., and the escape table does not escape quotes, dashes or dots (P3). An unknown block matches exactly one Pandoc block; a paragraph holding an unknown inline is compared by block kind only. Goldens and item bodies run one process each, the generated corpus in batches of 100 paragraphs, and document-start rules (`%`, `---`) as single-sample runs. CI is detected by a non-empty `CI` | OQ-12, OQ-19 |
| **MR-15** | Header keys as in §5.2.3. Darlings also carry `order`, following ADR-15 item 7 ("lists are ordered by a stored value") | OQ-14 |
| **MR-16** | `toml_edit` covers `book.toml`, item headers and the chapter entry inside `.deleted-*.toml`. The intent and `record.toml` are private machine records written and read by the same build, so they stay strict. `library.toml` is outside ADR-15 item 1 and is not touched | assessment journal 7, session I-3 |
| **MR-17** | Error changes as in §5.1.4; no new variant | assessment storage 9, journal 6 |
| **MR-18** | The "one intent shape" is the existing `Intent` struct; the eight operation tags stay. `text` holds chapter rewrites only, and `document` adds item creates, rewrites and removes. No intent removes a chapter file or writes the manifest outside `append`, `split`, `merge`, `delete`, `restore` and `metadata` | ADR-15 item 8 |
| **MR-19** | Recovery: a symlinked, non-regular or non-UTF-8 destination, or a symlinked parent, is `Diverged`. A divergence found while publishing stops publishing, reclassifies every write (the ones already published read as applied) and runs the retention path. A diverged removal retains nothing and leaves the file. A `conflicts/` that is itself not a real directory makes recovery fail with `CorruptJournal` and keep the intent (no unsafe write) | assessment journal 4, 5 |
| **MR-20** | Split inside a section: the first chapter keeps the id. The new chapter's first section gets a fresh marker when the new chapter holds a break, and is unmarked otherwise. Split exactly at a break: the break's mark becomes the new chapter's `first_section` and the break is removed. Merge: when the second chapter's first section is marked, the merge inserts `SectionBreak(that mark)` at the join, so the identity survives; otherwise it inserts nothing. Revert restores the stored before texts, as today | assessment journal 8 |
| **MR-21** | GTK: `is_plain_prose` stays the gate of `Library::save`, so a chapter with bold, a break, a marker, a stanza, a span or a placeholder is refused (OQ-17). FR-65: the smoke scenarios that stage an intent call `storage::fixture::stage_pending_text_save` and compile with `cfg(feature = "fixture")`. CI gains "Application smoke, fixture feature", diffed against `tests/golden/smoke-en-fixture.txt`. The default smoke golden loses only those lines, listed in the checkpoint. If the planner drops this Should, the hand-written intent stays, because the wire format of a chapter write does not change | OQ-17, FR-65 |
| **MR-22** | Escape additions are driven by the oracle; candidates are `~` and `^` (sub/superscript), `$` (math), `@` before a word character (citation), `^[` (inline note), a body-initial `%` (title block), a line that is only `---`, `___` or `***` inside prose, a paragraph starting with `\| `, and fancy list markers. Every rule goes into the one `RULES` table that the parser and serialiser share | assessment I3 |

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

<!-- OWNER: sp-architect.
     States that require special handling.
     Must include at minimum: empty-state, error-state, and concurrency cases. -->

**Empty states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | Empty chapter file (0 bytes) | Loads as today, as one empty body paragraph with `LineEnding::None`, and serialises back to 0 bytes. No marker is created (FR-09, FR-20) |
| EC-02 | Chapter that is only `[]{#s-<uuid>}` (with or without a final LF) | Typed: `first_section = Marked`, no block (MR-06), visible text empty, bytes identical (FR-10) |
| EC-03 | Chapter ending with `***` and nothing after it, or `***` then only a marker | A trailing empty section, with or without identity. Round trip is identical. An edit elsewhere marks the bare one (FR-09) |
| EC-04 | Two consecutive `***` lines (empty section between them) | Two typed breaks. At the next edit, both sections after them get markers. Visible text has two U+FFFC separated by the block LF |
| EC-05 | Missing `sections/`, `notes/` or `darlings/` folder | Empty name set, no report entry, never read as a deletion (FR-39). The first item write creates the folder durably (create, then fsync of the parent) inside the intent publish |
| EC-06 | Empty item folder that existed at load and is removed by sync before a write | The name sets are equal (empty both times), so the write proceeds. A folder replaced by a file is `ExternalChange` |
| EC-07 | Item file with a header and no body (file ends right after the closing `+++` LF) | Valid: the body is empty. Rewritten only if its record changes, and then in the canonical form `+++` LF header `+++` LF LF |
| EC-08 | Empty item file (0 bytes), typical of an interrupted sync | `DamagedItem { reason: MissingHeader }`. The book opens, nothing is deleted, and writes to that id are `InvalidItem` (FR-39 to FR-41, MR-10) |
| EC-09 | Placeholder with an empty reminder `[]{#p-<uuid> .placeholder}` | Typed placeholder with an empty `reminder` (FR-16). Distinct from the anchor shape by its attribute list |
| EC-10 | A note whose `order` equals another's, or a book with no notes | Sorted by `(order, uuid)`, deterministic. No notes gives an empty list and no folder |

**Grammar and canonical-or-unknown boundaries**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-11 | First-text break `*** {#s-<uuid>}` in an old development file | Unknown block (atomic, read-only) with identical bytes. It is not a break and does not join section-id checks (FR-06) |
| EC-12 | Marker in the middle of a section, or a second marker right after another | Unknown block. The section keeps the identity of the first, correctly placed marker (FR-07) |
| EC-13 | Marker with an uppercase UUID `[]{#s-0B9F...}` | Unknown block, as `foreign_uppercase_uuid_anchor` is today |
| EC-14 | Boundary-touching nesting `**a *b***`, `*a **b***`, `***a* b**`, `***a** b*` | Typed with Pandoc's reading (MR-02), each checked by the oracle. `***x***` is `Strong(Emphasis(x))` only |
| EC-15 | `****x****`, `**x*`, `* x*` (space-led emphasis), `_x_`, `__x__` | Unknown inline with raw bytes (FR-02). An edit inside one is `ProtectedContent` (FR-21) |
| EC-16 | Edit that deletes the text between two marks of one kind, which would make adjacent `**a****b**` | The rebuild merges adjacent same marks, because `Paragraph::new` refuses adjacent siblings with the same mark. The result passes `canonical_block` or the edit is refused; it is never written non-canonical |
| EC-17 | Span `[x]{.a .underline}`, `[x]{#a-<uuid>}` with text, `[[x]{.a}]{.b}`, `[x]{k="v}"}` | Unknown inline (MR-04): reserved token, nested span or braced value. Pandoc reads them as spans, but Stesura keeps them read-only |
| EC-18 | Span attribute list longer than 256 bytes, or holding a LF | Unknown inline |
| EC-19 | Placeholder reminder holding `*`, `[`, `]`, `\`, a backtick, `«»` | Escaped with the prose rules and read back equal. The oracle confirms Pandoc reads the same reminder text (FR-15, FR-24) |
| EC-20 | Placeholder span spread over two lines | The block is not one-line prose, so it loads unknown (rule for hand-wrapped paragraphs), bytes identical |
| EC-21 | Verse block where one line is a bare `\|`, `\| ` only, or `\|  text` (two spaces) | Whole block unknown (MR-03). An edit that would produce such a line in a typed stanza is `ProtectedContent` and the document is unchanged (FR-05) |
| EC-22 | Typing LF inside a stanza line, or deleting the LF between two stanza lines | LF splits the line inside the same stanza; removing it joins the two lines. Deleting the block separator between a stanza and a paragraph follows the existing merge rule (first block's kind wins) and must pass `canonical_block` |
| EC-23 | Prose holding `~x~`, `^x^`, `$x$`, `@name`, `^[x]`, a body-initial `%`, a line `---` | Escaped by the shared `RULES` table so Pandoc reads text, not markup (FR-24, MR-22). The oracle fails on any rule left out |
| EC-24 | Straight quotes, apostrophes, `--`, `...` in prose | Not escaped. Pandoc's smart typography changes their glyphs, and the oracle folds those glyphs on both sides (MR-14). Recorded in `docs/FILE-FORMAT.md` |
| EC-25 | Item body holding a typed-looking anchor, placeholder or marker | `parse_item_body` demotes it to unknown (MR-07), and it joins no uniqueness check. Building one with `BookDocument::new` is `InvalidDocument` |
| EC-26 | `+++` line inside the body of an item file | The first closing fence ends the header and the later line is body text. A body paragraph that is exactly `+++` is serialised escaped if the oracle shows Pandoc reads it as markup |

**Sections, identity and history**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-27 | Duplicate section id in two chapters | The first in manifest order keeps it. The later one is reported (`ReportedDuplicate`) and reassigned at the next edit of its chapter, with a copy of `sections/<old>.md` under the new id when that file exists (FR-11, FR-12, MR-07, MR-08) |
| EC-28 | Edit to chapter 1 while the duplicate is in chapter 2 | No reassignment in chapter 2: assignment runs only for the chapter being saved (MR-08) |
| EC-29 | Edit, then Undo, then Redo on a chapter that gained markers | Undo writes the before bytes (bare or duplicate again). Redo writes the persisted after bytes with the same ids (MR-08). A section-file copy made by the edit stays after Undo as an orphan, listed and never deleted (MR-12) |
| EC-30 | Deleting a section break whose section has a `sections/` file | The break is atomic, so covering it removes it whole. The marker goes with it, and the file becomes an orphan (FR-37): kept, listed, not rewritten |
| EC-31 | A selection that cuts into a break, anchor, placeholder or unknown block | `ProtectedContent`, document unchanged (FR-21). In an `EditingSession`, a refusal by the document layer leaves the session active, while any storage error, including `ExternalChange` found at the baseline check before any write, sets `requires_reopen`. Each test states which of the two applies |
| EC-32 | Split exactly at a break and merge of two chapters with marked first sections | Per MR-20: identities survive both ways, and the round trip split then merge restores the visible text plus one U+FFFC at the join when the second chapter was marked |
| EC-33 | A sync conflict copy `manuscript/<uuid>.sync-conflict-20261222-1200-ABC.md` | It is not a chapter, so it is never read as content. Its name joins the `Manuscript` name set, so a later appearance is `ExternalChange`. While it exists, duplicate reassignment for that chapter waits, and the chapter id is in `chapters_with_sync_copy` (FR-13) |

**Error states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-34 | `book.toml` with an unknown key and a comment, then a rename | The rename rewrites only the title value. The key, the comment and the key order are byte-identical, and `UnknownKeys { source: Manifest, count: 1 }` is in the report (FR-27, FR-28) |
| EC-35 | Item header with `schema_version = 3`, missing, negative or not an integer | `DamagedItem { reason: UnsupportedVersion }` for 3; `InvalidHeader` for the rest. Never written (FR-26) |
| EC-36 | Item file that is a symlink, a FIFO or a directory, a non-UTF-8 note, or `notes/` that is a symlink | `NotRegular` / `NotUtf8` entries, or `unreadable_folders = [Note]`. Nothing is followed or opened for write, and the book opens (FR-40, MR-10) |
| EC-37 | A library with a damaged book, a book with a pending intent and a just-recovered book shown in the shell | Canon **Bookshelf** (§6.6): the rows and the text state stay as today. Canon **Feedback** (§6.8): the recovery outcome keeps its current status surface, and no `AdwAlertDialog` or new modal is added. <!-- CANON GAP: §6.8 requires an AdwBanner for save or I/O errors; the shell has none yet (M6, OQ-25) --> |
| EC-38 | GUI save of a one-chapter book whose chapter holds bold, a break, a marker, a stanza, a span or a placeholder | `Library::save` refuses with `ProtectedContent`, and the file is unchanged (FR-66, MR-21) |
| EC-39 | Pending first-text intent naming `annotations` or `notes-index` | `CorruptJournal`, the intent is kept and the book stays blocked (§5.2.5). Never replayed with a guessed kind |
| EC-40 | Recovery where a destination became a symlink, a directory or non-UTF-8 | Diverged, so keep-both: the destination is untouched and the intended bytes go to `conflicts/<intent>/` (FR-52, MR-19) |
| EC-41 | Recovery where `conflicts/` is a symlink or a regular file | Recovery returns `CorruptJournal`, writes nothing, keeps the intent, and the book stays `RecoveryPending` (MR-19). Data-safe, with no partial retention |
| EC-42 | Diverged removal of a note during recovery | The file stays and nothing is retained for that write. The other writes follow keep-both (MR-19) |
| EC-43 | Pandoc absent locally, Pandoc 3.14 locally, Pandoc absent in CI | Absent locally: passes with the printed message. 3.14 locally: fails naming the version. Absent in CI: fails naming Pandoc (FR-59, FR-60) |
| EC-44 | Hostile item id in a manifest or intent (`../x`, an uppercase UUID) | `BookFile` is built only from a validated UUID. The intent is `CorruptJournal`, and the folder entry is ignored as not canonical |

**Concurrency and external change**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-45 | Sync adds `notes/<new>.md` after a book is opened, then the author saves text | `ExternalChange` before any write: the `Notes` name set differs (FR-38, MR-11). In a session this sets `requires_reopen` |
| EC-46 | Sync replaces a section file's bytes while the book is open, and a duplicate reassignment would copy it | Verify compares the recorded bytes, so `ExternalChange`. The copy is never made from stale bytes |
| EC-47 | Two Stesura handles on one book: handle A saves, handle B saves | B gets `ExternalChange` (baseline), as today. The per-book lock serialises the writes, and the listing taken meanwhile sees the manifest from before or after the rename |
| EC-48 | Orphan `.tmp*` file, directory or symlink in the book folder, `manuscript/` or an item folder | Excluded from name sets, never read, listed, reported or deleted (FR-57) |
| EC-49 | Divergence found between publishing write 2 and write 3 of a 4-write intent | Publishing stops. Writes 1 and 2 read as applied, write 3 diverged, write 4 pending, and the intended bytes of writes 3 and 4 are retained. The intent is cleared, `KeptBoth { retained: 2 }` is returned and the book opens (FR-53, MR-19) |
| EC-50 | A crash during retention (copy written, `record.toml` not yet) and recovery again | The record-less directory is skipped by `retained_copies`. The second recovery reuses identical copies (no clobber) and writes the record. No copy is overwritten (FR-54) |

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

Conventions: tests are described, not coded (AGENTS.md section 2: authored tests are distinguished from executed ones). Each bullet carries the FR, EC and MR it covers. "Fails with X" means a typed error and an unchanged input or document. All fixtures are synthetic and seeded (NFR-14). Tests sit next to the unit they test, in `crates/stesura-core/src/` (the oracle, the laws and the fault matrix are in-crate by MR-13). The retargeting of pre-rework tests is a table in §7.3.1, not a list here.

**Wave (a): codec and document model**

- [ ] `markdown::parse` marks (FR-01, EC-14) — parse then serialise gives the source bytes and the model for `**a**` (Strong), `***x***` (Strong(Emphasis(x))), `**a *b***` (Strong[a, Emph[b]]), `*a **b***` (Emph[a, Strong[b]]), `***a* b**` (Strong[Emph[a], b]), `***a** b*` (Emph[Strong[a], b]). Failure path: `****x****`, `**x*`, `* x*` and `** x**` are each one unknown inline with the exact raw bytes.
- [ ] `markdown::parse` underscore emphasis (FR-02, EC-15) — `_x_` and `__x__` inside prose and alone in a paragraph load as unknown inlines whose raw text is the source. Failure path: an edit that inserts text in the middle of the unknown inline fails with `ProtectedContent` and the document is equal to the original.
- [ ] `markdown::parse` retained marks (FR-03) — `*x*`, `[x]{.underline}`, `~~x~~` and `[x]{.flush}` (whole paragraph) load as Emphasis, Underline, Strike and ParagraphStyle::Flush, and serialise to their ADR-15 spelling. Failure path: `[x]{.flush}` around only part of a paragraph, and `[x]{.flush .underline}`, load as unknown or generic span and keep the bytes.
- [ ] `markdown::attributes` scanner (FR-18, EC-17, EC-18, MR-04) — accepts `.nuovo`, `#ref`, `k=v`, `k="two words"` and `.a #b k=v` and returns the bytes verbatim. Failure path, each returns "not a span" so the bracket is unknown: a token starting `#s-`, `#a-` or `#p-`; `.placeholder` outside the exact placeholder form; `.underline` or `.flush` in a longer list; a value holding a double quote, backslash, brace or LF (`k="v}"`); two consecutive spaces; a list of exactly 256 bytes accepted and one of 257 bytes refused; an LF inside the list.
- [ ] `markdown::inline` generic span (FR-18, OQ-05) — `[Ciao]{.nuovo}` is `Span` with inner text `Ciao`; bold, italic and an anchor inside the span text stay typed; `SpanAttributes::new` returns `None` for an invalid list. Failure path: `[[x]{.a}]{.b}` makes the outer bracket unknown, and `Paragraph::new` refuses a Span inside a Span at any depth with `InvalidDocument`.
- [ ] `markdown::parse` verse (FR-04, EC-21, MR-03) — two lines each starting `\| ` are one `Block::Verse` with two lines and serialise to the same bytes; a stanza line can hold marks. Failure path: a bare `\|` line, `\| ` followed by nothing, `\|  text` (two spaces) and a tab-led line each make the whole block unknown with identical bytes; a block that mixes a `\| ` line with a plain line is unknown.
- [ ] `document::Verse::new` (FR-04, FR-05) — builds from one or more non-empty lines. Failure path: no line, one empty line, a line whose visible text starts with a space or tab gives `InvalidDocument`; a line holding CR, NUL or U+FFFC gives `UnsupportedText`.
- [ ] `document::edit` stanza edits (FR-05, EC-22) — inserting text in a line keeps the stanza canonical and equal after serialise and parse; LF inside a line splits it into two lines of the same stanza; removing the LF joins them. Failure path: an edit that removes all text of a line, or leaves a space-led line, is refused with `ProtectedContent` (or leaves a canonical stanza) and never an invalid block.
- [ ] `markdown::parse` section breaks and markers (FR-06, FR-07, FR-10, EC-02, EC-03, EC-04, EC-12, EC-13) — placement matrix, one case per row, each also serialised back to the same bytes: marker as first block (typed, `first_section = Marked`); marker right after `***` (typed); marker-only chapter with and without final LF; chapter ending in `***`, and in `***` then a marker; two consecutive `***` lines. Failure path, each is an unknown block with identical bytes: a marker between paragraphs, a second marker in the same section, a marker with an uppercase UUID, a marker with a malformed UUID.
- [ ] `markdown::parse` first-text syntax (FR-06, EC-11) — `*** {#s-<uuid>}` is an unknown block, joins no section-id check, and serialises to the same bytes. Failure path: it is never typed as a break, and a following marker is judged on its own position.
- [ ] `document::Body::new` (FR-08, FR-10, FR-11) — a marked first section with no block is valid (marker-only chapter); the same section id twice is accepted; `first_section()` and `sections()` list the first section then one per break, in order. Failure path: no block with `Unmarked` gives `InvalidDocument`; a Newline ending after a final empty body paragraph gives `InvalidDocument`; the same `AnchorId` or `PlaceholderId` twice gives `DuplicateIdentifier` (a repeated `SectionId` must not).
- [ ] `document::offsets` (FR-08, FR-22, FR-23) — one U+FFFC per section break, anchor, placeholder and unknown block; positions are Unicode scalar positions with `è` and an emoji in the text; visible text omits marks, markers, placeholder reminder text and the chapter title; offsets of the text after a first-section marker equal those of the same chapter without it. Failure path: a position past the end is refused as today; the virtual newline between chapters cannot be removed by any replace range.
- [ ] `markdown::inline` anchor and placeholder (FR-14, FR-15, FR-16, EC-09, EC-19, EC-20) — `[]{#a-<uuid>}` is an Anchor; `[reminder]{#p-<uuid> .placeholder}` is a Placeholder holding the reminder; the empty reminder is a typed Placeholder; a reminder holding `*`, `[`, `]`, a backslash, a backtick and `«»` is written escaped and parses back equal. Failure path: a reminder that wraps over two lines makes the block unknown (hand-wrapped rule); an uppercase UUID is unknown; `Paragraph::new` refuses a reminder holding LF, CR, NUL or U+FFFC with `UnsupportedText`.
- [ ] `document::Paragraph::new` canonical-shape refusals (FR-01, EC-16, MR-02) — refuses Emphasis whose only child is Strong (it is `***x***`'s one model) and adjacent siblings with the same mark. Failure path: `canonical_block` returns false for a model that the parser would not read back, so an edit that deletes the text between `**a**` and `**b**` either merges to a canonical block or is refused with `ProtectedContent` (open question OQ-29 asks the architect to fix one outcome), and the result is never written non-canonical.
- [ ] `document::edit` atomic and unknown protection (FR-21, EC-31) — a selection that cuts into a section break, an anchor, a placeholder or an unknown block fails with `ProtectedContent` and leaves the document equal; a selection that covers the whole node removes it whole; resolving a placeholder is `replace` over exactly its one U+FFFC. Failure path: a range that starts inside an unknown inline and ends outside it is refused.
- [ ] `markdown::escape` `RULES` table (FR-24, EC-23, EC-24, EC-26, MR-22) — one case per rule, each proving escape then parse gives the original text: `~x~`, `^x^`, `$x$`, `@name`, `^[x]`, a body-initial `%`, a line that is only `---`, `___` or `***`, a paragraph starting `\| `, `1.`, `a)`, `(i)`, a body paragraph that is exactly `+++` in an item body. Failure path: straight quotes, apostrophes, `--` and `...` are not escaped; a table test asserts the parser and the serialiser read the same `RULES` table (one source), so a rule cannot be added to one side only.
- [ ] `markdown::demote` and `parse_item_body` (FR-19, EC-25, MR-07) — an anchor, a placeholder and a marker in an item body load as unknown inlines and blocks with identical bytes and take part in no uniqueness check; the two round-trip laws hold for `parse_item_body`. Failure path: `BookDocument::new` with an item body holding a typed anchor, placeholder or Marked section gives `InvalidDocument`.
- [ ] `document::section_identity::assign` (FR-09, FR-12, FR-13, EC-03, EC-04, EC-27, EC-28, MR-08) — pure function, ids from a counting closure. Cases: a sole unmarked section stays `Unmarked` and returns no assignment; a chapter with one break and no markers marks both sections; two consecutive breaks mark both later sections; a later duplicate gets a new id and `copied_from = Some(old)`; with `defer_duplicates = true` the duplicate keeps its id while bare sections are still marked; a second call on its own output returns no assignment (idempotent). Failure path: a duplicate that sits in another chapter is untouched when a different chapter is assigned; the closure is called exactly once per assignment.
- [ ] `BookDocument::section_issues` (FR-11, FR-37, EC-27, EC-30) — duplicates across two chapters list only the later boundary in manuscript order with the right `boundary` index (0 for a first section); a `SectionNote` with no marker in any chapter is in `orphans`. Failure path: a duplicate inside a chapter-local body that is an item body is not reported; a book with no markers reports nothing.
- [ ] `BookDocument::new` and `set_sections` (FR-31, EC-25) — accepts four parts; `notes()` and `darlings()` return in `(order, id)` order with equal order broken by id. Failure path: a repeated NoteId, DarlingId or SectionNote id gives `DuplicateIdentifier`; no chapter or a repeated chapter id gives `InvalidBook`; `placeholders()` and `set_placeholders` no longer exist (compile-time and source search, FR-25).
- [ ] `markdown::properties` laws (FR-19, FR-62, MC-01, NFR-02) — (1) `serialise_body(parse_body(s)) == s` for 10,000 seeded random strings and for every string of length up to 4 over at least 20 hostile characters including `{`, `}`, `+`, `.`, `-`, `|`, `~`, `^`, `$`, `@`, `%`, `[`, `]`, `*`, `_`; (2) `parse_body(serialise_body(b)) == b` for 10,000 seeded generated models; the same two laws for `parse_item_body`. Non-vacuity: the generator emits every node kind (Strong, Emphasis, Underline, Strike, Span, Verse, SectionBreak marked and unmarked, first-section marker, Anchor, Placeholder with and without text, Unknown block and inline) at least once per run, asserted by a counting check that fails when a kind is absent. Failure path: the suite fails when the serialiser is changed to drop the bold mark (scratch mutation, recorded in the checkpoint, FR-62).
- [ ] `markdown::performance` (NFR-05) — parse plus serialise of the synthetic 150,000-word, 100-chapter fixture; the test records the time and asserts it only under the release profile (at most 500 ms). Failure path: the same fixture with every kind of node generated stays byte-identical on round trip.

**Wave (b): storage layout and manifest**

- [ ] `storage::toml_doc` version gate (FR-26, EC-35) — `schema_version = 2` passes. Failure path, each a typed unsupported-version or invalid-header result with no write: `1`, `3`, missing, `-1`, `"2"` (string), `2.0` (float), `schema_version` set twice.
- [ ] `storage::toml_doc` unknown keys and rewrite (FR-27, FR-28, EC-34) — unknown top-level and nested keys are counted (count, not names, MR-09); setting one value rewrites only that line and keeps comments, key order and unknown keys byte for byte; setting a value to its current value leaves the bytes identical. Failure path: a document that is not valid TOML is a typed invalid-header result, never a panic.
- [ ] `storage::manifest` (FR-26, FR-27, EC-34) — a `book.toml` with an unknown key and a comment loads, reports `UnknownKeys { source: Manifest, count: 1 }`, and after a rename differs only in the title line; the chapter entry of a `.deleted-<uuid>.toml` file is kept verbatim (an unknown key in it survives delete and restore). Failure path: `book.toml` at version 1 or 3, with no `schema_version` or with a duplicate chapter UUID is refused before any write (`UnsupportedVersion` or `InvalidBook`).
- [ ] `storage::item_file` (FR-30, EC-07, EC-08, EC-26) — parses `+++` LF header `+++` LF LF body; writes the canonical form with exactly one blank line before the body; a file that ends right after the closing fence has an empty body and is rewritten as `+++` LF header `+++` LF LF only when its record changes; the first closing fence wins and a later `+++` line is body text. Failure path: a 0-byte file is `MissingHeader`; a file without a closing fence is `InvalidHeader` or `MissingHeader`; a CRLF-fenced file is damaged and left byte-identical (OQ-28).
- [ ] `storage::item_headers` (FR-31, FR-32, FR-33, EC-35, MR-15) — note target kinds `book`, `chapter`, `section` and `anchor` round trip with their ids; `order` integer; darling `[origin]` with `chapter`, optional `section`, `before`, `after`; section header holds only `schema_version`; an unknown key is kept and counted. Failure path: unknown target `kind`, a target missing its `id`, an uppercase or malformed id, a non-integer `order`, an `id` key inside a section header (the identifier is the file name only) each give `InvalidHeader` and the file is reported damaged.
- [ ] `storage::items` listing (FR-29, FR-32, EC-10, EC-44) — a folder with notes of equal `order` lists by `(order, uuid)` identically on every call; a note whose target chapter does not exist is listed with the target flagged unresolved; a book with no notes lists none and creates no folder. Failure path: file names that are not `<lowercase-hyphenated-uuid>.md` (uppercase UUID, a title-like name, `index.toml`, a `.tmp` name) are ignored, never read as content, never reported as damage.
- [ ] `storage::book_file` (FR-29, FR-36, FR-45, EC-44) — paths are built only from a kind and a validated UUID: `sections/<uuid>.md`, `notes/<uuid>.md`, `darlings/<uuid>.md` for all valid UUIDs. Failure path: a UUID text that is `../x`, contains a separator, is uppercase or has the wrong length is rejected at construction; there is no `Loose`, `Annotations`, `NotesIndex` or `DarlingsIndex` variant (source search test, FR-25, FR-35, FR-36).
- [ ] `storage::baseline` directory sets (FR-38, FR-39, EC-05, EC-06, EC-48, MR-11) — `BookDir::{Manuscript, Sections, Notes, Darlings}` record the sorted name set excluding `.tmp*`; an absent folder is the empty set and later empty equals unchanged; after a write the sets update from the intent's creates and removes. Failure path (each `ExternalChange` before any write): a file added, a file removed, one byte changed in a recorded file, a file replaced by a symlink or by non-UTF-8 bytes, an empty folder replaced by a regular file, a name set equal in size but different in names.
- [ ] `storage::load_report` (FR-28, FR-37, FR-40, NFR-09) — `LoadReport` lists unknown-key counts per source, damaged items as (kind, id, reason), unreadable folders, duplicate sections as (section, chapter, boundary), orphan sections and chapters with a sync copy. Failure path: every report and `ItemDamage` type has no `String` or `PathBuf` field (compile-time shape test), and the Display text of every new error and damage reason holds no path separator and no TOML parser text.
- [ ] `storage::items` damage classification (FR-40, FR-41, EC-35, EC-36) — a symlink, a FIFO and a directory in an item folder give `NotRegular`; non-UTF-8 gives `NotUtf8`; 0 bytes gives `MissingHeader`; broken TOML gives `InvalidHeader`; version 3 gives `UnsupportedVersion`; `notes/` that is a symlink gives `unreadable_folders = [Note]`. Failure path: no damaged entry is ever opened for writing or followed, and a write that targets one fails with `InvalidItem` and changes no file.
- [ ] `storage::listing` (FR-42, FR-43) — healthy, damaged (bad `book.toml`, version 3, missing manifest) and recoverable (pending intent) entries are distinct; a book that has only damaged item files is healthy. Failure path: one damaged book never fails the listing; `.tmp*` entries at library level do not appear.

**Wave (c): journal and recovery**

- [ ] `journal::record` intent validation (FR-44, FR-45, EC-39, EC-44, MR-18) — accepts each operation tag with its legal writes; `document` may create, rewrite and remove `section`, `note` and `darling` files; the manifest write is last when present. Failure path, each `CorruptJournal` and nothing written: manifest write not last; kind `annotations`, `notes-index` or `darlings-index`; a `text` operation holding an item write; a `document` operation holding a manifest write; a file id `../x` or uppercase; a path that does not equal the book layout; a repeated destination; a write with neither `before` nor `after`; an unknown field (strict) or `schema_version` other than 2.
- [ ] `journal::record` `state_after` (FR-34, FR-46) — rebuilds the item records of the post-state from an intent's creates, rewrites and removes. Failure path: a remove of a file recorded as absent in the baseline is flagged corrupt, and a create over a file recorded as present is flagged corrupt.
- [ ] `journal::replay` destination classification (FR-51, FR-52, EC-40, EC-42, MR-19) — destination with the old bytes is pending, with the new bytes is applied, any other bytes is diverged. Failure path: a symlink (file or parent), a directory, a FIFO and a non-UTF-8 file are diverged, never read through; a diverged removal leaves the file and retains nothing for that write.
- [ ] `journal::replay` mid-publish divergence (FR-53, EC-49) — for an intent of four writes, a divergence found before write 3: write 1 and 2 classify as applied, 3 as diverged, 4 as pending; publishing stops; the intended bytes of 3 and 4 are retained; the result is `KeptBoth { retained: 2 }`. Failure path: an interrupted second recovery after the stop converges to the same state.
- [ ] `journal::retained` (FR-54, EC-41, EC-50) — `retained_copies` lists copies by intent, skips a directory without `record.toml`, reuses identical bytes already present (no clobber) and writes the record last; `read_retained` returns the bytes. Failure path: a damaged `record.toml` gives `CorruptJournal` (no longer `InvalidSidecar`); a `conflicts/` that is a symlink or regular file gives `CorruptJournal`, writes nothing, keeps the intent and leaves the book `RecoveryPending`.
- [ ] `journal::text_save` builder (FR-09, FR-12, FR-13, EC-28, EC-33, MR-08) — a changed chapter with bare sections gets markers in the saved bytes; an unchanged chapter is not in the intent at all; a duplicate reassignment adds a section-file create (byte copy) in the same intent when the old id has a file, and none when it has not; a sibling `<chapter-uuid>.sync-conflict-*` defers only duplicate reassignment. Failure path: a sibling named `<other-uuid>.sync-conflict-x` or `<chapter-uuid>.conflict` does not defer; the chapter being saved is the only chapter assigned.
- [ ] `journal::deletion` and `merge_change` section-aware split and merge (FR-48, EC-32, MR-20) — split inside a section keeps the id in the first chapter and marks the new chapter's first section only if it holds a break; split exactly at a break moves the break's mark to the new chapter's `first_section` and drops the break; merge with a marked second chapter inserts `SectionBreak(mark)` at the join and with an unmarked one inserts nothing; split then merge restores the visible text plus one U+FFFC at the join when the second chapter was marked. Failure path: revert restores the stored before-texts byte for byte; chapters without markers keep the pre-rework results.
- [ ] `journal::fault` and `fault_matrix` reach declaration (FR-49, FR-63) — each operation, including item create, rewrite and remove, declares one stage point, two per write and one per clear, and the matrix enumerates every (operation, step) pair. Failure path: a completeness check fails when a pair is removed (scratch mutation, recorded), and fails when a new operation is added without a matrix row.
- [ ] `storage::fixture::stage_pending_text_save` (FR-65, MR-21) — with feature `fixture`, builds the intent with the real builder and stops after it is durable; `recover_pending` then replays it. Failure path: it returns the errors of `save_document` before publishing (stale baseline gives `ExternalChange`); the function does not exist without the feature (default build compiles without it).

**Shell and session**

- [ ] `ui::error_text` (FR-64, NFR-11) — every `Error` variant has a message, including `InvalidItem` with the new msgid; the Italian text is present; no message holds a path. Failure path: the `InvalidSidecar` msgid no longer exists in the catalog source, and `tests/test_catalogs.py` fails on a hardcoded user string.
- [ ] `ui::library_text` (FR-55, FR-64) — matches on `BookState`, `DamageReason` and `RecoveryOutcome` stay exhaustive with no wildcard arm; text for `KeptBoth { retained }` uses the plural form. Failure path: adding a variant without a text arm does not compile.
- [ ] `Body::is_plain_prose` (FR-66, EC-38) — true for plain prose with italic only; false for bold, a break, a marked first section, a stanza, a span and a placeholder. Failure path: `Library::save` on a one-chapter book with any of these returns `ProtectedContent` and the file bytes are unchanged.
- [ ] `editing_session::persist_text` (EC-29, EC-31, MR-08) — after an edit that adds markers, the session records the persisted manuscript, so Undo writes the before bytes and Redo writes the same ids again. Failure path: a refusal by the document layer leaves the session active; a storage error, including `ExternalChange` found at the baseline check, sets `requires_reopen`; each test states which applies.

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

Conventions: real temporary directories, deterministic UUIDs and seeds, synthetic text (NFR-14). Item-file, journal and recovery tests use the real filesystem and the real intent builder. The Pandoc scenarios run the real Pandoc 3.15 binary. Every error scenario asserts a typed error, no panic, and the byte state of the book.

**Pandoc conformance and CI (FR-58 to FR-61, NFR-03, NFR-04)**

- [ ] `markdown::pandoc_oracle` goldens (FR-58, FR-61) — each of the 23 chapter goldens and each item-file body runs through `pandoc -f markdown` with the Lua structure writer, one process each, and matches the model in visible text and in italic, bold, underline, strike, flush, verse, break, marker, anchor and placeholder structure; an unknown block matches exactly one Pandoc block; smart-typography glyphs are folded on both sides. Error scenario: a golden with a deliberately wrong spelling in a scratch sample (`~x~` unescaped) fails and names the sample.
- [ ] `markdown::pandoc_oracle` generated corpus (FR-58, FR-24, NFR-03) — at least 1,000 seeded paragraphs in batches of 100 plus the document-start rules (leading `%`, `---`, `+++` in an item body) as single-sample runs; zero mismatches in under 120 s on the CI runner. Error scenario: a rule removed from `RULES` in a scratch run makes at least one sample fail (every escape rule is exercised by at least one sample).
- [ ] `markdown::pandoc_oracle` the five nesting shapes and verse, span, marker, placeholder text (FR-01, FR-04, FR-15, FR-18, EC-14, EC-19) — Pandoc reads `**a *b***`, `*a **b***`, `***a* b**`, `***a** b*` and `***x***` as the model says; a placeholder reminder with `* [ ] \ ` and a backtick is read by Pandoc as that exact text inside a span with id and class `placeholder`; `_x_` is read by Pandoc as emphasis while Stesura keeps it unknown (the comparison is by block kind for unknown inlines). Error scenario: a bare `\|` line is compared as an unknown block (one Pandoc block) and not as a stanza.
- [ ] `markdown::pandoc_oracle` environment check (FR-59, FR-60, EC-43) — driven by an injected environment (the `CI` value, the path, the reported version), no real `PATH` change. Scenarios: `CI` non-empty and no `pandoc` fails naming Pandoc; `CI` non-empty with 3.14 fails naming the version; `CI` unset and no `pandoc` passes and prints "pandoc 3.15 not found: conformance check not performed"; `CI` unset with 3.14 fails naming the version; `CI` set to the empty string behaves as unset. Error scenario: Pandoc exits non-zero, prints Lua error text, or prints a line the test cannot parse: the test fails with that sample named, never passes.
- [ ] `tests/test_packaging.py` Pandoc contract (FR-59, NFR-04) — reads `.github/workflows/application.yml` and `container/Containerfile`: both name Pandoc 3.15 and the same sha256 `b1b952cf…ddac`; the install step is in the `checks` job before "Core tests (counted)"; no `apt` Pandoc; the install checks the digest before extracting; the job does not override `CI`. Error scenario: a copy of the workflow with a different digest, a missing step or an apt install makes the check fail (negative fixtures in the test).
- [ ] counted core test gate in `application.yml` (FR-60, NFR-04) — the gate counts the core tests, reports ignored = 0 and the floor equals the measured post-rework count (raised in the close commit, never lowered). Error scenario: a scratch `#[ignore]` on the oracle test fails the gate.

**Library load, save and round trip (FR-19, FR-20, FR-26 to FR-28, FR-61, MC-01)**

- [ ] `Library::load` then `save` without edits on every golden book (FR-20, FR-61) — the 25 regenerated golden books (every item kind, unknown nodes, an unknown TOML key, a `loose/` folder) load and save and every file is byte-identical, with unchanged modification times for files the save did not need to write; no golden holds `*** {#s-`, `annotations.toml` or an index file. Error scenario: a golden that holds first-text syntax fails the golden-content check.
- [ ] `Library::load` with damaged parts (FR-28, FR-40, EC-34 to EC-36) — a book with three notes of which one has a broken header, a damaged section file, an unknown key in `book.toml` and one in a note header opens; two notes are readable; the report names each; the chapters load. Error scenario: `book.toml` with `schema_version = 3` or broken TOML makes the book a damaged listing entry and `load` fails with a typed error, with no write.
- [ ] mutation of the book with a damaged item present (FR-41, EC-36) — a text save, a rename and an append in a book holding a damaged note, a damaged section file and a symlinked `darlings/` folder succeed for the other files and leave the damaged ones byte-identical. Error scenario: a rewrite of the damaged note, and a section-file create inside the symlinked folder, each fail with `InvalidItem` and change no file.
- [ ] hand-edited chapter content (FR-19, FR-20) — a 0-byte chapter loads as one empty body paragraph with `LineEnding::None` and saves to 0 bytes (EC-01); mutated goldens (CRLF, hand-wrapped paragraphs, headings, lists, links, `_x_`, a `+++` line, first-text syntax) load, serialise to the source bytes and save without edits leaving the file unchanged. Error scenario: a chapter that is invalid UTF-8 does not parse as text and is reported as a non-readable chapter by the existing rule, with no write.

**Item files through the journal (FR-34, FR-35, FR-36, FR-38, FR-39, FR-46)**

- [ ] item lifecycle, one scenario per kind (FR-34, FR-29 to FR-33) — in an open book, create a note, a Darling and a section file, rewrite each, remove each: after every step the files equal the request, the baseline is refreshed so the next step needs no reload, no index file exists, the chapter bytes are unchanged (a Darling cut leaves no mark, FR-33), and the first create makes the folder with a durable create then parent sync (EC-05). Error scenario: creating an id that already exists, rewriting an id that does not exist and removing an id that does not exist each fail with a typed error and change no file.
- [ ] external change on item folders (FR-38, EC-45, EC-46, EC-47) — after opening: a note added by another tool, a section file edited, a Darling removed, and a `.tmp` file added. The first three make the next mutation fail with `ExternalChange` before any write; the `.tmp` file does not. Error scenario: a section-file edit between building a duplicate-section copy and publishing makes the save fail with `ExternalChange` and never copies stale bytes; two handles on one book: A saves, then B fails with `ExternalChange`, and the per-book lock serialises two threads that start together.
- [ ] absent and emptied folders (FR-39, EC-05, EC-06, EC-08) — a book without `sections/`, `notes/` and `darlings/` loads with no report entries and saves with no folder created; an empty item folder removed by sync before a write does not block the write; a 0-byte note is `MissingHeader`, listed, untouched after a chapter save. Error scenario: a folder replaced by a regular file is `ExternalChange` for a write and `unreadable_folders` at load.
- [ ] legacy and foreign files (FR-35, FR-36, EC-11, EC-39) — a book that holds `annotations.toml`, `notes/index.toml`, `darlings/index.toml`, `outline.toml` and a `loose/` folder with a file: load, text save, split, merge and delete leave all of them byte-identical and absent from word counts; the `notes/` listing ignores `index.toml`. Error scenario: a pending first-text intent that names kind `annotations` or `notes-index` is `CorruptJournal`, is kept, and the book stays blocked and is listed as recoverable (never healthy), never replayed with a guessed kind.
- [ ] replay idempotence (FR-46) — an intent that creates one note, rewrites one Darling and removes one section file, replayed one, two and three times from the same pre-state, gives the same final state each time. Error scenario: replay when the removed file is already gone, and when the created file is already present with the new bytes, raises no error.

**Section identity through save, recovery and history (FR-09, FR-12, FR-13, FR-17, EC-27 to EC-33)**

- [ ] text save assigns identity (FR-09, FR-12) — a chapter with a bare `***`: load and save with no edit changes no file; an edit anywhere in that chapter writes a marker after the break; an edit in another chapter does not mark it. A chapter with a duplicate section id (inside one chapter, and across two chapters) keeps both sections on load; the first edit of the later chapter gives the later section a new id, creates the section-file copy and fills `section_reassignments()` with `data_copied = true`. Error scenario: a duplicate whose old id has no section file reassigns with `data_copied = false` and creates no file.
- [ ] sync conflict copy defers reassignment (FR-13, EC-33) — with `manuscript/<chapter-uuid>.sync-conflict-20261222-1200-ABC.md` present, an edit leaves the duplicate and lists the chapter in `chapters_with_sync_copy`; the conflict copy is never read as a chapter; after removal (and a reload) the next edit reassigns. Error scenario: appearance of the copy after opening is `ExternalChange`; a sibling with another chapter's UUID does not defer.
- [ ] interruption of an identity-assigning save (FR-12, FR-50) — the save that marks sections and copies a section file is interrupted at every journal step: after recovery either the markers and the copy both exist or neither does, no section data is lost and the book loads. Error scenario: a divergence on the section-file destination at the publish step ends in keep-both, with the chapter bytes still published.
- [ ] Undo and Redo of an identity-assigning edit (EC-29, MR-12) — edit, Undo, Redo: Undo writes the before bytes, Redo writes the persisted after bytes with the same ids; the copy made by the edit stays after Undo as an orphan (listed in `orphan_sections`, never deleted). Error scenario: an external change to the chapter between Undo and Redo makes Redo fail with `ExternalChange` and sets `requires_reopen`.
- [ ] placeholder resolution in a session (FR-17) — resolve (replace over the one U+FFFC), then Undo: bytes are identical to the original and the identifier is the same; then Redo removes it again. Error scenario: a placeholder resolve with a stale book (file changed on disk) fails with `ExternalChange` and the span stays.
- [ ] section deletion and orphans (FR-37, EC-30) — deleting a section break whose section has a file removes the break and marker, keeps the file, lists it in `orphan_sections` after reload; a later save leaves it byte-identical. Error scenario: a request to rewrite the orphan through a section note whose marker is absent from every chapter succeeds only as an explicit item write, never as a side effect of a text save.

**Recovery and the fault matrix (FR-44 to FR-56, FR-63, MC-02)**

- [ ] fault matrix (FR-49, FR-50, FR-63) — every operation (text save, document save, append, split, merge, delete, restore, rename, reorder, item create, item rewrite, item remove) is failed at every numbered step (each stage, each destination write, manifest commit, each clear); after `recover_pending` the book loads, every word flushed before the failure is present, the state equals the uninterrupted reference or the pre-state, and the item content is fully present or fully removed. Error scenario: a second fault during recovery still converges to the uninterrupted state; the completeness check fails when a pair is missing.
- [ ] keep both versions after external edit (FR-51, FR-55, MC-02) — at every pending step the destination is edited outside: recovery leaves the on-disk file, writes the intended bytes under `conflicts/<intent-uuid>/` with a record last, clears the intent, returns `KeptBoth { retained: n }` and the book opens. Error scenario: the same with the manifest destination edited; the outcomes are `NothingPending` with no intent and `Replayed` with a replayable one.
- [ ] non-regular destinations (FR-52, EC-40) — a destination that is a symlink (target bytes recorded), a directory, a FIFO and a file with invalid UTF-8 each end in keep-both with the destination untouched, the symlink target unchanged and the intent cleared. Error scenario: a symlinked parent folder is diverged and nothing is written through the link.
- [ ] mid-publish divergence (FR-53, EC-49) — a four-write intent where write 3's destination is changed externally after writes 1 and 2 were published: writes 1 and 2 stay, every on-disk file is kept, intended bytes of 3 and 4 are under `conflicts/`, `KeptBoth { retained: 2 }` and the book opens and shows the on-disk content. Error scenario: divergence in the last write retains only that write; a second recovery returns `NothingPending`.
- [ ] retained copies are never deleted (FR-54, EC-41, EC-50) — after two conflicts with the same destination path, later saves, splits, deletes and a further recovery leave both copies byte-identical and enumerated; a crash after the copy and before `record.toml` is repaired by the next recovery without overwriting. Error scenario: `conflicts/` replaced by a symlink or regular file makes `recover_pending` fail with `CorruptJournal`, keep the intent, write nothing and leave the book `RecoveryPending`.
- [ ] pending intent blocks (FR-47, FR-43) — with a pending intent naming item files, `load` and every mutation fail with the recovery-required error and change no file; `Library::list` shows a recoverable entry, distinct from damaged; after `recover_pending` the book loads with the recovered content and lists healthy. Error scenario: a corrupt intent file lists the book as recoverable (never healthy) and keeps the file.
- [ ] baseline versus recovery outcomes (FR-56) — a rename after an external edit of `book.toml`, and a text save after an external edit of a chapter, fail with `ExternalChange` (never a recovery outcome) and the external bytes are intact. Error scenario: the same operation after `recover_pending` on a fresh handle succeeds.
- [ ] operation parity (FR-44, FR-48) — each operation (text batch save, append, split, merge, delete, restore, metadata change, item create, rewrite, remove) builds an intent of one shape and its observable result equals the pre-rework scenario (the retargeted `acceptance`, `merge_change` and deletion tests). Error scenario: an intent built by hand with the manifest not last, or with an item write inside `text`, is refused as corrupt.
- [ ] orphan temporary files (FR-57, EC-48) — a stray `.tmp*` file, directory and symlink in the book folder, `manuscript/` and each item folder, and a temporary file left by an injected staging fault: listing, load and recovery succeed, the entries are untouched and never reported as damage or as `ExternalChange`. Error scenario: a `.tmp` name that collides with an intent destination does not change the outcome.

**Shell and gates (FR-64, FR-65, FR-66)**

- [ ] GTK smoke (FR-64) — `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` stdout equals `tests/golden/smoke-en.txt` apart from lines changed on purpose and listed in the checkpoint; Italian smoke with `--expect-locale it` and `tests/keyboard_smoke.py` pass. Error scenario: any unlisted diff line fails the golden diff.
- [ ] GTK smoke with feature `fixture` (FR-65, MR-21) — the failure smoke stages its pending intent through `storage::fixture`, its stdout equals `tests/golden/smoke-en-fixture.txt`, and a search of `src/ui/smoke/` finds no intent TOML literal (`operation =`, `[[writes]]`). Error scenario: a default build (no feature) compiles, and its smoke golden lacks only the staged-intent lines.
- [ ] shell save gate (FR-66, EC-38) — a one-chapter book holding `**x**` (and, in turn, a break, a marker, a stanza, a span, a placeholder) is refused by the editor save with an explicit error and an unchanged file; a plain prose book saves in canonical bytes. Error scenario: the file is open in the editor and changed externally; the save fails with `ExternalChange` text and does not overwrite.
- [ ] library view (FR-64, EC-37, canon §6.6, §6.8) — damaged, recoverable and recovered books keep their Bookshelf rows and text state; the recovery outcome keeps its current feedback surface; no `AdwAlertDialog` or other new modal; `InvalidItem` text appears through the current surface. Error scenario: recording of the §6.8 `AdwBanner` canon gap (OQ-25), not implementation.

**Contract gates (NFR-06 to NFR-12, FR-67)**

- [ ] build and dependency gates (NFR-08, NFR-10) — `cargo build --locked -p stesura-core --no-default-features` exits 0; `cargo tree -p stesura-core --no-default-features` lists no GTK, GIO, GLib or Adwaita package; `Cargo.lock` gains no package entry and the only manifest change is `toml_edit` as a direct dependency; `cargo deny --locked check advisories bans licenses sources`, `tests/test_flatpak.py`, `tests/test_features.py` and `tests/test_packaging.py` exit 0. Error scenario: a second new dependency, or a `toml_edit` version other than 0.22.27, fails the check.
- [ ] quality gates (NFR-06, NFR-07, NFR-12) — `cargo test --locked --workspace --no-default-features` and `--all-features`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0; `cargo doc --no-deps -p stesura-core` reports no more than the 18 recorded warnings; `storage.rs` is at most 1,333 lines; each of the attribute scanner, the item-file codec and the TOML-document handling is its own file; every one of the 431 baseline tests is kept, retargeted or deleted with a reason in §7.3.1. Error scenario: a baseline test missing from the ledger fails the review.
- [ ] security checks (security-baseline rules 2, 3, 4, 6; STRIDE: tampering and information disclosure at the filesystem boundary) — hostile names and bytes at every external boundary: item file names (`../x`, uppercase UUID, a name with a NUL or a separator, a very long name), manifest chapter ids, intent file ids, symlinks and FIFOs in item folders and in `conflicts/`, non-UTF-8 text in item files and intents, an oversize attribute list, a header with a very large integer `order`; each is rejected or treated as diverged or damaged without a panic, without a write outside the book folder, and without any path, TOML text or UUID of another book in the error message. Error scenario: the Pandoc download in CI is pinned by checksum, and a wrong digest stops the job before the binary is installed (contract test above).
- [ ] documents in the same commits (FR-67) — review of each commit's diff by the verifier: a grammar commit (a2 to a5) changes `docs/FILE-FORMAT.md`, `docs/SPECIFICATION.md` §14.1 and `docs/references/pandoc.md` as needed; a layout commit (b2) changes the layout sections; a journal commit (c1 to c3) changes the journal text; the close commit changes the `DEVELOPMENT.md` checkpoint listing each contract change, executed gates with results, unexecuted gates (exact-SHA CI, Flatpak dispatch) and remaining gaps. Error scenario: a code commit with no matching document change fails the review (a manual check, OQ-35).
- [ ] MC-01 and MC-02 re-evidence on the exact SHA (FR-62, FR-63, NFR-01, NFR-02) — on a clean tree at the candidate SHA, the property laws and golden round trips run under the release profile in under 60 s, and the fault matrix runs; the checkpoint records the SHA, the commands, the test counts and the results; scratch mutations (drop the bold mark in the serialiser; remove one matrix pair) fail the suite and are recorded. Error scenario: the exact-SHA CI run and the Flatpak workflow are recorded as pending until the owner authorizes push and dispatch (NFR-13); they are not recorded as passed.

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

The canon file `docs/canon/ui-design-bible.md` exists. Only FR-64 is UI-visible (the library view with damaged, recoverable and recovered books, §6.6 Bookshelf and §6.8 Feedback). The bible requires an `AdwBanner` for save or I/O errors (§6.8); that pattern belongs to M6 and is recorded here as a canon gap, so the row asserts that current surfaces are kept. Every other FR is core-only and has feature-intrinsic assertions.

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | a chapter source with `**Nessuno**` and `***mai***` | it is parsed and serialised | the model holds Strong and Strong+Emphasis marks and the output equals the source byte for byte |  |
| FR-01 | a model with bold text spanning part of a word | it is serialised and parsed again | the model is equal and the bold span is written as `**x**` only | The bold-as-unknown test in `markdown::parse` tests |
| FR-02 | a paragraph `_ombra_` and a paragraph `__forte__` | each is parsed | each is an unknown node and the serialised output equals the source |  |
| FR-02 | an unknown node from `_ombra_` | an edit tries to split it or insert text inside it | the edit is refused with a typed error and the document is unchanged |  |
| FR-03 | one golden paragraph per spelling | each is parsed and serialised | each yields its typed node and the original bytes | Existing mark goldens under `crates/stesura-core/tests/golden/` |
| FR-03 | `*a*b` beside `«`, `’` and `—`, and `Dell’*«altro»*che` | they are parsed and serialised | typed italic is kept and the bytes are identical |  |
| FR-04 | a block of two lines `\| Il fiume non risponde,` and `\| la notte nemmeno.` | it is parsed and serialised | one stanza block with two verse lines is produced and the bytes are identical | The Poetry paragraph tests in `markdown::parse` and `document::edit` |
| FR-04 | a block whose second line is a bare `\|` or has no space after the bar | it is parsed | the whole block is an unknown block with its raw bytes and serialises identically |  |
| FR-05 | a stanza of two lines | text is inserted in line two and the result is serialised and parsed | the model is equal and every line starts with `\| ` |  |
| FR-05 | a stanza of two lines | an edit removes all text of line one | the result is still a canonical stanza or the edit is refused with a typed error, and never an invalid block |  |
| FR-06 | paragraphs separated by a line `***` | the chapter is parsed and serialised | a section break node sits between the paragraphs and the bytes are identical | The scene-break tests in `markdown::parse` and `markdown::serialise` |
| FR-06 | a line `*** {#s-<uuid>}` (first-text syntax) | it is parsed | it is not read as a typed break with an identity and it serialises to the same bytes | The `*** {#s-…}` golden assertion in `markdown::serialise` |
| FR-07 | a chapter starting with a marker and another marker after a `***` | it is parsed | both markers are typed section identities |  |
| FR-07 | a marker between two paragraphs, and a second marker in one section | the chapter is parsed and serialised | each misplaced marker is an unknown block and the bytes are identical |  |
| FR-08 | a chapter with a leading marker and no `***` | it is parsed | the body reports the first-section identifier and the block list holds no marker block |  |
| FR-08 | the same chapter | offsets are computed and a split-join at the section start is attempted | offset arithmetic equals that of the chapter without the marker |  |
| FR-09 | a chapter with a bare `***` and no markers | it is loaded and saved without edits | no file changes and no identifier is created |  |
| FR-09 | the same chapter | a text edit is applied and saved | the section after the break has a marker in the saved bytes | The bare-`***`-as-unknown tests |
| FR-10 | a chapter whose last section is only a marker | it is parsed and serialised | an empty section with its identifier exists and the bytes are identical |  |
| FR-10 | the same chapter | offsets are computed | the empty section adds no visible character other than the break |  |
| FR-11 | a chapter with two markers of one UUID, each after a `***` | it is loaded and saved without edits | both sections survive and the bytes are identical |  |
| FR-11 | the same chapter | the sections are listed | the first section owns the identifier and the second is reported as duplicate |  |
| FR-12 | a chapter with a duplicate identifier whose section file holds data | a text edit is applied | the later section has a new identifier, a new section file holds a copy of the data, and a load report entry names the old and new identifier |  |
| FR-12 | the same state | recovery interrupts the edit at each journal step | after recovery either both changes or neither exist and no section data is lost |  |
| FR-13 | a chapter with a duplicate identifier and a sibling file named like a sync conflict copy of it | a text edit is applied | no identifier is reassigned and the duplicate stays reported |  |
| FR-13 | the same chapter after the conflict copy is removed | a text edit is applied | the reassignment happens |  |
| FR-14 | a paragraph with an anchor | it is edited around the anchor, saved and reloaded | the anchor keeps its UUID and position and the bytes outside the edit are identical |  |
| FR-14 | the same paragraph | an edit tries to delete half of the anchor span | the edit is refused with a typed error or removes the whole atomic node |  |
| FR-15 | a paragraph with a placeholder whose reminder contains `*`, `[`, `\` and `«»` | it is parsed and serialised | the reminder text is stored in the node and the bytes are identical |  |
| FR-15 | a placeholder span whose reminder contains a line break | it is parsed | it is not a typed placeholder, it stays unknown, and the bytes are identical | The `annotations.toml` placeholder-record tests |
| FR-16 | a paragraph with an empty-reminder placeholder | it is parsed and serialised | a typed placeholder with empty text exists and the bytes are identical |  |
| FR-17 | an editing session with a chapter holding a placeholder | the placeholder is resolved and then Undo is applied | the span disappears and then returns with identical bytes and identifier |  |
| FR-18 | a paragraph `[Ciao]{.nuovo}` | it is parsed and serialised | a typed span with inner text `Ciao` exists and the bytes are identical |  |
| FR-18 | the same paragraph | the inner text is edited and the chapter serialised | the attribute bytes `{.nuovo}` are unchanged and only the text differs | The attribute-freezes-text tests |
| FR-19 | all strings of length up to 4 over the hostile alphabet and the seeded random corpus | each is parsed and serialised | the output equals the input in every case |  |
| FR-19 | mutated golden chapters (CRLF, hand-wrapped paragraphs, headings, lists, links, `_x_`) | each is parsed and serialised | the output equals the input and no chapter fails to load |  |
| FR-20 | a golden book with every item kind | it is loaded and saved with no edit | the bytes and modification state of every file are unchanged |  |
| FR-20 | a book containing unknown nodes and an unknown TOML key | it is loaded and saved with no edit | no file is rewritten |  |
| FR-21 | a document with an unknown block, a section break, an anchor and a placeholder | an edit selection cuts into each of them in turn | each edit is refused with a typed error and the document equals the original |  |
| FR-21 | the same document | an edit removes the virtual newline between chapters | the edit is refused and the manuscript is unchanged |  |
| FR-22 | a chapter with one of each atomic node and a text with `è` and an emoji | visible text and offsets are computed | each atomic node counts one U+FFFC and positions are scalar positions |  |
| FR-22 | the manuscript of two chapters | positions across the chapter boundary are computed | one virtual newline separates the chapters |  |
| FR-23 | a chapter with bold, a marker, a placeholder with reminder text and a title | visible text is computed | it contains none of the markup, marker, reminder or title text |  |
| FR-23 | the same chapter before and after adding a marker | offsets of the following text are compared | they are equal |  |
| FR-24 | sample paragraphs with `~x~`, `^x^`, `$x$`, `1.`, `a)`, `(i)`, a leading `%`, a leading `---`, `\|` and `\` | each is serialised and read by Pandoc 3.15 | the visible text equals the original prose |  |
| FR-24 | the same samples | they are parsed back | the model equals the original and the bytes are stable | The escape-table tests in `markdown::escape` |
| FR-25 | the built workspace | a search of the sources for `PlaceholderRecord`, `annotations.toml` and `SceneBreak(SceneId)` runs | it finds none outside archived documents |  |
| FR-25 | a book created by the new code | its folder is listed | no `annotations.toml` exists |  |
| FR-26 | `book.toml` and a note header written by the library | they are read back | each holds `schema_version = 2` |  |
| FR-26 | a book whose `book.toml` or item header has `schema_version = 1` or `3` | a mutation is attempted | a typed unsupported-version error is returned and no file changed | The three `VersionProbe` tests |
| FR-27 | a `book.toml` with an unknown key and a comment | a chapter title is changed | the rewritten file keeps the unknown key and the comment and differs only in the title line |  |
| FR-27 | a note header with an unknown key | the note order value is changed | the unknown key is still present | The `deny_unknown_fields` rejection tests |
| FR-28 | a book whose `book.toml` and one note header hold unknown keys | it is loaded | it loads, and the report names each document and key |  |
| FR-28 | the same book | it is loaded and saved without edits | no file is rewritten |  |
| FR-29 | a book with one item of each kind | it is created and its folder listed | the three paths match the layout and no file name contains a title |  |
| FR-29 | a note whose UUID is not a valid lowercase hyphenated UUID, or a name with `..` | it is read or written | it is refused with a typed error and no path outside the book is touched |  |
| FR-30 | a note file with header and body | it is read and rewritten without change | the header and body are separated, parsed and the bytes are identical |  |
| FR-30 | an item file with no closing `+++`, or no blank line after it | it is read | it is reported as a damaged item with a typed reason and its bytes are untouched |  |
| FR-31 | a chapter with a section that has no data, tag or card note | the book is saved | no file exists under `sections/` for it |  |
| FR-31 | a section file whose header repeats the identifier with a different value | it is read | it is reported as damaged and not used |  |
| FR-32 | four notes with targets of every kind and two equal order values | the notes are listed twice | the order is by value then UUID and is identical in both runs |  |
| FR-32 | a note whose target chapter does not exist | the notes are listed | the note is listed with its target flagged unresolved and its file is untouched |  |
| FR-33 | a chapter and a Darling created from a cut passage | the chapter bytes are compared before and after apart from the removed text | no identifier or marker for the Darling is in the chapter |  |
| FR-33 | a Darling whose origin chapter was deleted | it is read | it loads with its origin kept as written |  |
| FR-34 | an open book | a note, a Darling and a section file are created, rewritten and removed in turn | after each step the files match the request and the baseline is refreshed |  |
| FR-34 | an item file changed on disk since opening | a rewrite of that item is requested | it is refused with `ExternalChange` and no file changes |  |
| FR-35 | a book with notes, Darlings and sections | all operations are run | no index file appears in the book folder |  |
| FR-35 | a book that contains an `annotations.toml` file | it is loaded and saved | the file is not read, rewritten or deleted | The sidecar index tests in `storage::sidecar` |
| FR-36 | a book with a `loose/` folder holding a file | it is loaded, edited and saved | the folder and file are byte-identical and absent from word counts |  |
| FR-36 | the sources of the core | `loose` is searched as a file kind | no `BookFile` variant or reader for it exists |  |
| FR-37 | a `sections/<uuid>.md` whose marker is absent from every chapter | the book is loaded and saved | the file is unchanged and the report lists it |  |
| FR-37 | the same book | a chapter edit is saved | the orphan file is still present |  |
| FR-38 | an open book and a new note file added externally | a mutation is attempted | it is refused with `ExternalChange` and no file changes |  |
| FR-38 | an open book and a section file removed or edited externally | a mutation is attempted | it is refused with `ExternalChange` and no file changes | The `external_change` tests that record absent index files |
| FR-39 | a book whose `notes/` folder was never created, and one with an empty note file | each is loaded | neither book reports notes as deleted and the empty file is reported as damaged, not removed |  |
| FR-39 | the same books | a mutation of a chapter is saved | the empty file is untouched |  |
| FR-40 | a book with three notes of which one has an invalid TOML header | it is loaded | the book opens, two notes are readable and the report names the damaged one |  |
| FR-40 | a book with a damaged section file | it is loaded | the chapters load and the book is listed healthy |  |
| FR-41 | a book with a damaged note file | any operation on other items is saved | the damaged file is byte-identical afterwards |  |
| FR-41 | the same book | an edit of the damaged note is requested | it is refused with a typed error and no file changes |  |
| FR-42 | a library with two healthy books, one with a bad `book.toml`, one with `schema_version = 3` | it is listed | the two healthy books are listed and two damaged entries have distinct typed reasons |  |
| FR-42 | a library with a book that has damaged item files only | it is listed | the book is a healthy entry, not a damaged one | The two listing tests near `storage.rs` lines 590 and 627 |
| FR-43 | a book with a pending intent that names item files | the library is listed | the book is a recoverable entry |  |
| FR-43 | the same book after recovery | the library is listed | the book is a healthy entry |  |
| FR-44 | each operation (batch save, append, split, merge, delete, restore, metadata change, item create, rewrite, remove) | its intent is built | every intent has the same shape and the manifest write, if present, is last |  |
| FR-44 | a hand-built intent with the manifest write not last | it is validated | it is refused as a corrupt journal |  |
| FR-45 | an intent read from disk that names `../x` or a title-like name | it is validated | it is refused as corrupt and nothing is written |  |
| FR-45 | an intent that names a section, a note and a Darling file | it is validated and replayed | each path equals the layout of the book | The sidecar-kind tests in `journal::record` |
| FR-46 | an item-file intent applied once | it is replayed twice more | the files are identical after each replay |  |
| FR-46 | an intent that removes a note file | it is replayed after the file is already gone | the result is the same and no error is raised |  |
| FR-47 | a book with a pending intent | it is loaded and a mutation is attempted | both are refused with the recovery-required error and no file changes |  |
| FR-47 | the same book after `recover_pending` | it is loaded | it loads and contains the recovered content |  |
| FR-48 | the existing acceptance scenarios of each operation | they are run on the reworked storage | every assertion of the pre-rework scenarios still passes |  |
| FR-48 | a book with section markers and item files | a split and a merge are applied | markers and section data are carried and unknown nodes are not rewritten | The `acceptance` and `merge_change` tests that build chapters by the first-text grammar |
| FR-49 | the fault matrix | every (operation type, step) pair is injected | each pair runs and the matrix lists them all, none skipped |  |
| FR-49 | an item-file create, rewrite and remove | each is injected at staging, at every destination write, at manifest commit and at clearing | each pair is covered | The `fault_matrix` scenes that use sidecar documents |
| FR-50 | a failure injected at each step of each operation | recovery runs | the book loads and the flushed words are present |  |
| FR-50 | a failure injected during an item-file removal | recovery runs | the item content is either fully present or fully removed, never half written |  |
| FR-51 | a pending intent whose chapter destination was edited externally | `recover_pending` runs | the on-disk chapter is untouched, the intended bytes are under `conflicts/<intent-uuid>/`, a record exists, the intent is cleared and the outcome is `KeptBoth` |  |
| FR-51 | the same book afterwards | it is loaded | the book opens and shows the on-disk content | The `Error::Conflict` abort tests in `journal::replay` |
| FR-52 | a pending intent whose destination is a symlink, one whose destination is a directory, and one whose destination holds invalid UTF-8 | recovery runs on each | each ends in keep-both with the destination untouched and the intent cleared |  |
| FR-52 | the same intents | the link target of the symlink is inspected afterwards | it is unchanged |  |
| FR-53 | an intent of three writes with the second destination changed externally after the first was published | recovery runs | the first write stays published, every on-disk file is kept, the intended bytes of the whole intent are under `conflicts/<intent-uuid>/`, and the outcome is `KeptBoth` |  |
| FR-53 | the same book | it is loaded | it opens |  |
| FR-54 | a book with two retained copies | later saves, splits, deletes and a second recovery run | both copies are byte-identical and still enumerated |  |
| FR-54 | a second conflict with the same destination path | recovery runs again | the new copy is stored under its own intent directory and the earlier one is untouched |  |
| FR-55 | a book with no intent, one replayable intent and one conflicting intent | `recover_pending` runs on each | the outcomes are `NothingPending`, `Replayed` and `KeptBoth` with count |  |
| FR-55 | the shell code | its matches on the outcome are compiled | they are exhaustive without a wildcard |  |
| FR-56 | a book opened, then `book.toml` edited externally | a rename is attempted | `ExternalChange` is returned and no file changes |  |
| FR-56 | a book opened, then a chapter edited externally | a text save is attempted | `ExternalChange` is returned and the external bytes are intact | The tests that match `Error::Conflict` |
| FR-57 | a book with a stray `.tmp*` file, directory and symlink, and a temp file left by an injected staging fault | it is listed, loaded and recovered | listing and loading succeed, and the entries are untouched and never reported as damage |  |
| FR-58 | the golden chapters and item-file bodies | the test runs with Pandoc 3.15 | every sample matches |  |
| FR-58 | a deliberately wrong spelling in a temporary sample (for example `~x~` unescaped) | the test runs | it fails and names the sample |  |
| FR-59 | the application workflow | it is read and linted | a Pandoc 3.15 install step with a checksum precedes the test step, with no apt Pandoc |  |
| FR-59 | a CI environment variable `CI` set and no `pandoc` on the path | the conformance test runs | it fails with a message naming Pandoc and does not skip |  |
| FR-60 | no `pandoc` on the path and `CI` unset | the conformance test runs | it passes with a printed message that Pandoc is missing and the check was not performed |  |
| FR-60 | the counted-test gate | it counts the core tests | the ignored count is 0 |  |
| FR-61 | the golden fixtures | they are searched for `*** {#s-`, `annotations.toml` and index files | no match is found |  |
| FR-61 | every regenerated golden | it is read by the oracle test | it matches Pandoc | The 25 golden books and 23 chapter goldens |
| FR-62 | the final commit and a clean tree | the property and golden suites run under the release profile | they pass and the log, SHA and test counts are recorded in `DEVELOPMENT.md` |  |
| FR-62 | a generated corpus | a hand-injected defect in the serialiser is introduced in a scratch run | the suite fails, proving the laws are not vacuous |  |
| FR-63 | the final commit and a clean tree | the fault matrix runs | every (operation, step) pair passes and the count, SHA and result are recorded in `DEVELOPMENT.md` |  |
| FR-63 | the matrix | one pair is removed in a scratch run | the completeness check fails |  |
| FR-64 | the reworked workspace | `cargo run -p stesura -- --smoke` runs under Xvfb | its stdout equals `tests/golden/smoke-en.txt` apart from lines changed on purpose and listed in the checkpoint |  |
| FR-64 | an Italian locale and the keyboard smoke | `--smoke --expect-locale it` and `tests/keyboard_smoke.py` run | both pass, and `tests/test_catalogs.py` passes with no hardcoded string | The smoke goldens and `error_text` and `library_text` test lists |
| FR-64 | the library view with a damaged book, a recoverable book and a recovered book, and the canon `ui-design-bible.md` §6.6 Bookshelf and §6.8 Feedback | they are shown | the entries keep their current Bookshelf rows and text state, the recovery outcome keeps its current feedback surface, no new modal dialog appears, and the canon gap for the §6.8 `AdwBanner` pattern is recorded rather than implemented |  |
| FR-65 | the sources of `src/ui/smoke/` | they are searched for intent TOML literals | none is found and the failure smoke still passes |  |
| FR-66 | a one-chapter book whose chapter holds `**x**` | the editor saves | the save is refused with an explicit error and the file is unchanged |  |
| FR-66 | a one-chapter plain prose book | the editor saves | the save succeeds and the file bytes are the canonical form | The `is_plain_prose` tests |
| FR-67 | each commit that changes the grammar or layout | its diff is read | the matching documents change in that commit |  |
| FR-67 | the final checkpoint | it is read | it lists each contract change, the executed gates with results, the unexecuted gates and the remaining gaps |  |


#### 7.3.1 sp-qa enrichment (added; no row above was changed)

Every Must FR above already has at least two rows (happy and negative), so these rows add the negative and edge cases that the assessment gaps and §6.1 still leave open, and a second row for the four Should FRs that had one.

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-12 | two chapters that carry the same section id, the later one holding a section file | the later chapter is edited and saved | the first chapter keeps the id and its bytes, the later section has a new id and a copy of the file, and the report names old and new | |
| FR-12 | the same book | the first chapter is edited and saved | the later chapter is not changed and no copy is made (assignment runs only for the chapter being saved) | |
| FR-15 | a placeholder reminder holding `]`, a backtick, `\`, `*` and `«»` | the chapter is serialised and read by Pandoc 3.15 | Pandoc yields the same reminder text in a span with the id and class `placeholder` and the model parses back equal | |
| FR-16 | `[]{#p-<UPPERCASE-UUID> .placeholder}` and `[x]{#p-<uuid> .placeholder .extra}` | each is parsed | each is an unknown inline with identical bytes, never a typed placeholder | |
| FR-17 | a placeholder in an editing session whose chapter was edited on disk after opening | the placeholder is resolved | the edit fails with `ExternalChange`, the span stays and the session requires reopening | |
| FR-19 | a chapter with CRLF line ends, a final line without LF, and a lone CR | it is parsed and serialised | the bytes are identical and the file loads | |
| FR-24 | an item body that is exactly `+++` and a body whose first line is `%` | each is serialised, written to an item file, read by Pandoc 3.15 and parsed back | Pandoc reads the text, the item header is still found by the first closing fence, and the model parses back equal | |
| FR-26 | headers with `schema_version = "2"`, `2.0`, `-1` and no key | each is read | each is damaged (items) or refused (book.toml) with a typed result and no file changes | |
| FR-29 | files named `<UPPERCASE-UUID>.md`, `my-note.md` and `index.toml` in `notes/` | the book is loaded | none is read as a note, none is reported as damaged, and none is deleted or rewritten | |
| FR-38 | a name set that has the same size but a different name after sync | a mutation is attempted | it fails with `ExternalChange` before any write | |
| FR-41 | a damaged note, a symlinked `darlings/` and a text save | the save runs | the chapter changes, the damaged note is byte-identical and the symlink is untouched | |
| FR-44 | a hand-built intent of operation `text` holding a note write, and one of operation `document` holding a manifest write | each is validated | each is refused as `CorruptJournal` and nothing is written | |
| FR-45 | an intent with an uppercase UUID, a path with `..`, a repeated destination and a write with neither before nor after | each is validated | each is refused as `CorruptJournal` and nothing is written | |
| FR-46 | an intent that creates a note and whose file already holds the new bytes | it is replayed | the result is the same file and no error | |
| FR-49 | the fault matrix after a new operation is added to the code with no row | the completeness check runs | it fails and names the operation | |
| FR-51 | a diverged removal of a note (the file was edited externally) in an intent that also rewrites a chapter | recovery runs | the note file is untouched, nothing is retained for that write, and the chapter write follows keep-both (EC-42) | |
| FR-52 | a FIFO at a destination | recovery runs | recovery does not block on it, ends in keep-both and the FIFO remains | |
| FR-55 | a recovery that retains three copies | the outcome is read | it is `KeptBoth { retained: 3 }` and the shell text uses the plural of the count | |
| FR-56 | a book opened and then a new `sections/<uuid>.md` added externally | a rename is attempted | `ExternalChange` is returned, which is not a recovery outcome, and no file changes | |
| FR-57 | a `.tmp` file added to `notes/` after opening | a chapter save is attempted | the save succeeds (the name set excludes `.tmp*`) and the file is untouched | |
| FR-58 | the Pandoc process exits non-zero or prints a line the test cannot parse | the conformance test runs | it fails naming the sample, and never passes | |
| FR-59 | Pandoc 3.14 on the path with `CI` set | the conformance test runs | it fails naming the version | |
| FR-60 | Pandoc 3.14 on the path with `CI` unset | the conformance test runs | it fails naming the version and does not skip | |
| FR-60 | `CI` set to the empty string and no Pandoc | the conformance test runs | it behaves as unset: it passes with the printed message | |
| FR-62 | the generator at a fixed seed | the non-vacuity check runs | every node kind (bold, span, stanza, marked and bare break, first-section marker, anchor, placeholder with and without text, unknown block and inline) appears at least once, and the check fails when one is absent | |
| FR-64 | an `Error::InvalidItem` reaches the shell | the message is shown | the text is the new msgid in English and in Italian, appears in the existing feedback surface per canon §6.8, adds no modal (canon gap for `AdwBanner`, OQ-25), and holds no path | `error_text` tests |
| FR-65 | a default build without feature `fixture` | the workspace is built | it compiles, and `storage::fixture` is absent from the public API | |
| FR-65 | a build with feature `fixture` | the failure smoke runs | it stages a pending intent through the helper, recovery replays it, and the output equals `tests/golden/smoke-en-fixture.txt` | The failure smoke in `src/ui/smoke/failure.rs` |
| FR-66 | one-chapter books holding, in turn, a break, a marker, a stanza, a span and a placeholder | the editor saves each | each is refused with an explicit error and the file is unchanged | |
| FR-67 | the diff of the commit that removes the sidecar indexes | it is read | `docs/FILE-FORMAT.md` and the layout text of `docs/SPECIFICATION.md` §14 change in the same commit | |

#### 7.3.2 Retargeting ledger (NFR-07)

Pre-rework tests the assessment lists, with the action and the stronger or equal assertion that replaces them. The ledger is completed in the checkpoint for all 431 baseline tests; deletion needs a reason.

| Pre-rework test (module) | Action | Replacing assertion |
|---|---|---|
| `storage::sidecar` nine tests (`each_schema_round_trips_its_records`, `serialised_files_start_with_version_two`, `empty_lists_are_valid_and_a_bare_version_is_an_empty_list`, `other_versions_are_unsupported_even_with_unknown_fields`, `untrustworthy_text_is_invalid_sidecar`, `duplicate_ids_in_every_schema_are_invalid_sidecar`, `malformed_darling_origin_is_invalid_sidecar`, `errors_carry_no_path_or_source_text`, `symlinked_and_zero_byte_index_files_are_invalid_sidecar`) | Delete with the module (FR-35, wave b2); behaviour moves | item-file and header round trip, unknown-key keeping (replaces "other versions even with unknown fields": version 3 is `UnsupportedVersion` whatever the other keys), `InvalidItem` for a damaged item, path-free messages, symlinked and 0-byte item files (FR-40, NFR-09) |
| `storage::baseline` tests (`created_sidecar_is_external_change`, `deleted_sidecar_is_external_change`, `unchanged_book_verifies_and_absent_sidecar_stays_absent`, `replaced_by_non_utf8_or_symlink_is_external_change`, `external_edit_of_each_recorded_file_is_external_change`, `one_byte_difference_is_external_change`, `verify_does_not_modify_the_directory`) | Retarget to item folders | the same assertions on `sections/`, `notes/` and `darlings/` name sets and bytes; an absent folder is the empty set; `.tmp*` excluded; verify still does not modify the directory |
| `journal::fault_matrix` scenes that use sidecar documents; `every_operation_recovers_at_every_journal_step`, `declared_reach_is_one_per_stage_two_per_write_and_one_per_clear`, `second_fault_during_recovery_still_converges_to_the_uninterrupted_state` | Retarget and extend | item create, rewrite and remove operations added; completeness check added; the three laws kept as they are |
| `journal::fault_matrix::destination_edited_outside_keeps_both_versions_at_every_pending_step` and the `Error::Conflict` abort tests in `journal::replay` | Retarget | keep-both for external edit, symlink, directory, FIFO, non-UTF-8 destination and mid-publish divergence (FR-51 to FR-53); a test that expected an aborting error now expects `KeptBoth` |
| `journal::record` sidecar-kind validation tests | Retarget | the removed kinds are `CorruptJournal` and the new kinds are valid only with a validated UUID (FR-45) |
| `acceptance`, `merge_change` and `storage.rs` tests that build chapters by the first-text grammar (the two listing tests near lines 590 and 627, the three `VersionProbe` tests, the `deny_unknown_fields` rejection tests) | Retarget (listing, version) and invert (strict rejection) | listing keeps healthy and damaged entries; version probes use `toml_edit` and the same refusal; unknown keys are kept and reported instead of refused (assertion changes on purpose, ADR-15 item 1; reason recorded) |
| `markdown::parse` and `markdown::serialise` tests for `SceneBreak`, `*** {#s-…}`, bare `***` as unknown, Poetry paragraph, bold as unknown | Retarget or invert | typed break, `*** {#s-…}` unknown, bare `***` typed, stanza block, bold typed (assertions invert on purpose; reason recorded) |
| `markdown::escape` tests | Keep and extend | every old escape case stays; new cases per added rule (MR-22) |
| `markdown::properties` laws, non-vacuity list and `HOSTILE_ALPHABET` | Retarget and extend | laws unchanged in meaning; generator and alphabet extended (FR-62) |
| `is_plain_prose` tests | Keep and extend | the gate also refuses a marker, a break, a stanza, a span and a placeholder (FR-66) |
| `golden` books (25) and chapter goldens (23) | Regenerate, review against Pandoc | no first-text syntax; each read by the oracle (FR-61) |

#### 7.3.3 Coverage audit (sp-qa consistency check)

- FR coverage: 67 of 67 FRs have at least one acceptance row in §7.3; every Must FR has at least two rows; every Should FR (FR-16, FR-17, FR-57, FR-65) has at least two rows after §7.3.1; the Could FR-13 has two.
- Edge-case coverage (§6.1, EC-01 to EC-50): each EC maps to at least one unit (§7.1) or integration (§7.2) test above. EC-01, EC-02 to EC-04, EC-09, EC-11 to EC-13, EC-14 to EC-26: §7.1 parse, escape and attribute bullets. EC-05, EC-06, EC-08, EC-10, EC-34 to EC-36, EC-44, EC-45 to EC-48: §7.1 storage bullets and §7.2 item-file scenarios. EC-27 to EC-33: `section_identity::assign`, `journal::text_save`, §7.2 section-identity scenarios. EC-37, EC-38: shell scenarios. EC-39 to EC-43, EC-49, EC-50: §7.1 journal bullets and §7.2 recovery scenarios; EC-43 in the oracle environment check.
- Endpoint coverage: this spec defines no HTTP endpoint. The contract surfaces of §5.1 are the `Library` operations, `recover_pending`, `retained_copies`, `read_retained`, the load report, the journal wire format and the fixture helper; each has at least one success scenario and one error scenario in §7.2.
- Testability findings are in §8 (OQ-28 to OQ-36); none blocks the plan.

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

No conflict with the product vision was found (§1.5). The assumptions below are also repeated in the return message of sp-pm. The first six come from the assessment's open questions and the owner's decisions of the brainstorm phase.

- [ ] **OQ-01** — [ASSUMED] MC-01 and MC-02 keep the meaning they had in the first M4 plan: MC-01 is the round-trip law suite (model round trip and byte-exact source round trip, with goldens), MC-02 is the fault-injection matrix of every operation at every journal step (FR-62, FR-63). If the owner means other criteria, these two rows change.
- [ ] **OQ-02** — [ASSUMED] Bold plus italic is written `***x***` when both marks cover exactly the same text; when they overlap partially, bold is the outer mark and italic the inner (`**a *b* c**`); any other nesting loads as an unknown node. The architect fixes the exact canonical form in §5 (assessment question 1; FR-01). **[RESOLVED by sp-architect]** MR-02: Emphasis and Strong nest both ways as Pandoc 3.15 reads them; `***x***` is `Strong(Emphasis(x))`, and Emphasis whose only child is Strong is refused (§5.4).
- [ ] **OQ-03** — [ASSUMED] An empty placeholder reminder `[]{#p-<uuid> .placeholder}` is a legal typed placeholder, so that an author who clears the reminder never reaches an unrepresentable state (assessment question 2; FR-16). **[RESOLVED by sp-architect]** MR-05: confirmed, the empty reminder is a typed placeholder.
- [ ] **OQ-04** — [ASSUMED] A verse block is typed only when every line starts with `| ` (bar and space); a block with a bare `|` line or any other line is an unknown block. The Pandoc oracle may relax this if Pandoc reads a bare `|` as an empty verse line (assessment question 3; FR-04). **[RESOLVED by sp-architect]** MR-03: confirmed as assumed; a bare `|` line makes the block unknown, and an edit that would create one is `ProtectedContent`.
- [ ] **OQ-05** — [ASSUMED] A bracketed span nested inside another bracketed span makes the outer construct an unknown node, while italic, bold, underline, strike and flush marks may sit inside a generic span's text (assessment question 4; FR-18). This is the conservative reading of canonical-or-unknown. **[RESOLVED by sp-architect]** MR-04: confirmed; attribute grammar and reserved tokens fixed in §5.4.
- [ ] **OQ-06** — [ASSUMED] Section identifiers are unique per book, with a duplicate across chapters handled like a duplicate inside one chapter (first in manuscript order keeps it, FR-11, FR-12); anchor and placeholder identifiers keep the existing book-wide uniqueness check. Markers, anchors and placeholders inside the body of a note, Darling or section file are not typed (unknown) in this milestone, so they join no uniqueness check (assessment question 5). **[RESOLVED by sp-architect]** MR-07: confirmed; item bodies are read with `parse_item_body`, which demotes identifiers.
- [ ] **OQ-07** — [ASSUMED] The duplicate-section notice and the unknown-key report reach callers as a core load report (a field of the opened book), not as UI; the GTK shell shows neither in this milestone (assessment question 6; FR-12, FR-28). **[RESOLVED by sp-architect]** MR-09: `OpenedBook::load_report()` and `section_reassignments()` (§5.1.3).
- [ ] **OQ-08** — [ASSUMED] Per-item failure policy: a damaged note, Darling or section file never blocks a book from opening and is never rewritten or deleted; a damaged chapter cannot occur because any chapter content loads (FR-40, FR-41). A damaged `book.toml` still makes the book a damaged library entry. **[RESOLVED by sp-architect]** MR-10 (§5.4), with `ItemDamage` reasons in §5.1.3.
- [ ] **OQ-09** — [ASSUMED] The directory-level baseline treats any difference in the set of file names or bytes of an item folder since opening as an external change when a mutation is attempted, and a missing folder is the empty set, never a deletion (FR-38, FR-39). **[RESOLVED by sp-architect]** MR-11: name sets of `manuscript/`, `sections/`, `notes/`, `darlings/`, excluding `.tmp*`.
- [ ] **OQ-10** — [ASSUMED] Undo scope: item-file writes made by a core operation are not in the `EditingSession` Undo history (`Action::Text` holds chapters only); this limit is documented in the checkpoint and revisited in M5. **[RESOLVED by sp-architect]** MR-12: confirmed; the orphan copy after Undo is listed, never deleted.
- [ ] **OQ-11** — [ASSUMED] `document` stays `pub(crate)` and `markdown` stays `pub`; the Pandoc oracle test lives inside the crate, so no new public API is exported for it. **[RESOLVED by sp-architect]** MR-13: confirmed; report types use `Uuid`.
- [ ] **OQ-12** — [ASSUMED] The oracle test detects CI by the `CI` environment variable (set by GitHub Actions) and checks `pandoc --version` for 3.15; a locally installed other version is treated as a failure with an explicit message, not a skip (FR-59, FR-60). **[RESOLVED by sp-architect]** MR-14: confirmed; Lua structure writer, smart-typography folding, pin equal to `container/Containerfile`.
- [ ] **OQ-13** — [ASSUMED] Evidence on the exact SHA is the local run of the gates recorded with the SHA; exact-SHA CI results and the Flatpak workflow are recorded as pending until the owner authorizes push and dispatch (FR-62, FR-63, NFR-13). The lockfile is unchanged (`toml_edit` 0.22.27 is already locked), and Flatpak vendoring is checked by `tests/test_flatpak.py` only.
- [ ] **OQ-14** — [ASSUMED] Minimal header keys now fixed in the core (the architect names them in §5): a note holds `target` and `order`; a Darling holds `origin` (chapter, section, nearby words); a section file holds only optional data keys plus `schema_version`; every item header may hold unknown keys. `docs/FILE-FORMAT.md` leaves exact keys to each feature, so this rework sets the smallest set that makes FR-32 and FR-33 testable. **[RESOLVED by sp-architect]** MR-15 and §5.2.3; Darlings also carry `order`.
- [ ] **OQ-15** — [ASSUMED] The identifier of a bare `***` section is assigned at the next saved text edit of that chapter wherever in the chapter the edit occurs, never at load or on a save without edits (FR-09). **[RESOLVED by sp-architect]** MR-08: assignment runs in the text-save builder for each changed chapter, and the session records the persisted manuscript so Redo keeps the ids.
- [ ] **OQ-16** — [ASSUMED] A sync conflict copy of a chapter is a sibling file in `manuscript/` whose name contains `sync-conflict` (the Syncthing convention); FR-13 is Could because ADR-15 defers tolerant loading (STO-11) and the pattern is a guess. **[RESOLVED by sp-architect]** MR-08: a sibling name starting with `<chapter-uuid>.sync-conflict-` in `manuscript/`.
- [ ] **OQ-17** — [ASSUMED] A chapter that is not plain prose (it holds bold, a section break or any typed node beyond text) stays refused by the single-chapter GUI save, so the editor cannot drop markup it cannot show (FR-66). **[RESOLVED by sp-architect]** MR-21: confirmed.
- [ ] **OQ-18** — [ASSUMED] Placeholder resolution (FR-17) is a core edit reached through `EditingSession`; no UI action is added. **[RESOLVED by sp-architect]** MR-05: resolving is `EditingSession::replace` over the placeholder's one U+FFFC; no new API.
- [ ] **OQ-19** — [ASSUMED] Pandoc samples for NFR-03: at least 1,000 generated paragraphs and a 120 s limit are targets set here, not ADR values. **[RESOLVED by sp-architect]** MR-14: goldens one process each, generated corpus in batches of 100 paragraphs.
- [ ] **OQ-20** — [ASSUMED] The `storage.rs` size bound of NFR-06 (not above 1,333 lines) and the rule that each new job has its own file are targets set here from the assessment, not ADR values.
- [ ] **OQ-21** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] UI for notes, Darlings and sections, and the notice for a duplicate section or unknown key in the interface (M6, M7).
- [ ] **OQ-22** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] `loose/` cards (OUT-07), characters and other item kinds, `outline.toml`.
- [ ] **OQ-23** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Tolerant loading of incomplete synced folders (STO-11), listing sync conflict copies, journal and lock outside the synced folder, a newer book opened read-only, `requires` list, `README.txt`, merge by identifier from a common ancestor, the STO-05 adjacent conflict chapter and the reconcile UI.
- [ ] **OQ-24** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Changing `EditingSession` signatures or its history unit (M5); item-file history.
- [ ] **OQ-25** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Banner-based error presentation required by `ui-design-bible.md` §6.8 (canon gap, M6).
- [ ] **OQ-26** — Wave order: wave (a) removes `PlaceholderRecord`, which ripples into `storage.rs`, `text_save.rs`, `journal.rs`, `append.rs`, `metadata_change.rs` and `fault_matrix.rs`, so waves (a) and (b) share a compile unit. The architect and planner decide whether wave (a) adapts those signatures or lands together with wave (b); this spec requires only that every commit builds and passes its gates. **[RESOLVED by sp-architect]** MR-01: wave (a) adapts every caller of the removed placeholder record and of the section rename in the same commit (§4.0).
- [ ] **OQ-27** — [CANON GAP, sp-architect] The Spec Impact trigger fires: the rework changes a public contract, the on-disk book format (grammar, `sections/`, `notes/`, `darlings/` item files, no index files). But `docs/canon/spec/` does not exist, so no canon slice can receive a delta, and §6.2 is omitted (`spec-impact-trigger.md` §5.2 step 1). The owner decides whether to seed the spec canon (for example `canon-from-spec` from `docs/FILE-FORMAT.md` and `docs/SPECIFICATION.md` §14) before this plan closes, so the format change is recorded as deltas. §6.3 Help Impact is omitted because no help root exists (`AGENTS.md` declares no `help-root`, and `docs/help/` is absent).

- [ ] **OQ-28** — [TESTABILITY, sp-qa, not blocking] The item-file grammar says "LF only" but does not say what a CRLF-fenced item file is. The tests assert only a damaged result (MissingHeader or InvalidHeader) with the bytes left unchanged. The architect may fix the exact reason so the test can assert one value.
- [ ] **OQ-29** — [TESTABILITY, sp-qa, not blocking] EC-16 allows two outcomes for an edit that would leave adjacent same marks: a merged canonical block or `ProtectedContent`. The unit test asserts the invariant (never written non-canonical, document valid or unchanged) but cannot pin one result. The architect should choose one.
- [ ] **OQ-30** — [PENDING GATE, sp-qa] The end-to-end checks of FR-59 and NFR-04 (the Pandoc install step runs on the runner, the exact-SHA log shows the oracle test executed on 3.15, the counted floor passes) can be observed only after the owner authorizes push and CI. Locally the plan has the static contract test, the environment-check test and a real Pandoc 3.15 run. These stay pending in the checkpoint, never passed (NFR-13, OQ-13).
- [ ] **OQ-31** — [TESTABILITY, sp-qa] FR-51 says the intended bytes of every diverged destination are written to `conflicts/`, while EC-42 (MR-19) says a diverged removal retains nothing. The tests follow EC-42 for removals and FR-51 for writes. Confirm this reading, and if wanted, add the removal exception to FR-51.
- [ ] **OQ-32** — [TESTABILITY, sp-qa] FR-13 relies on the name prefix `<chapter-uuid>.sync-conflict-` (OQ-16, a guess). The tests pin that exact prefix and a negative case for other names. A sync tool that names copies another way does not defer reassignment; this is accepted for now and revisited with STO-11.
- [ ] **OQ-33** — [RISK, sp-qa, not blocking] FR-60 makes a missing Pandoc pass locally with a message, so the CI gate depends on the `CI` variable being set. The contract test checks that the workflow does not unset or override `CI` in the job, and the install step runs before the counted test. A runner without `CI` would pass silently; the counted-test log must show the printed message absent.
- [ ] **OQ-34** — [PROCESS, sp-qa] The "hand-injected defect in a scratch run" proofs of FR-62 and FR-63 (drop the bold mark; remove one matrix pair) are manual procedures, not automated tests. Their evidence is the command, the failing output and the SHA recorded in the checkpoint. The completeness check of the matrix is automated; the non-vacuity check of the generator is automated.
- [ ] **OQ-35** — [PROCESS, sp-qa] FR-67 (documents change in the same commit as the code) has no automated test; the verifier reviews each commit diff. A small contract script that fails when a file under `crates/stesura-core/src/markdown/` or `storage/` changes with no document change would be a possible later addition, outside this plan.
- [ ] **OQ-36** — [TESTABILITY, sp-qa] NFR-05 (500 ms on the release profile) depends on the hardware. The unit test records the time and asserts only under the release profile; on shared CI runners the bound may flake. The checkpoint records hardware and the result; the planner decides whether CI asserts it or only the local release run does.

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
