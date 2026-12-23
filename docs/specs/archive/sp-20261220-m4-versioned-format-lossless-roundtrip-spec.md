> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] M4 — Versioned format with lossless round-trip

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 4
```

**Date**: 2026-12-20
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: pending
**Status**: archived
**Archived-date**: 2026-12-22
**Plan ref**: `docs/plans/sp-20261220-m4-versioned-format-lossless-roundtrip-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section. -->

The parent specification (`docs/specs/lp-20261217-stesura-1-0-spec.md`) plans Stesura to 1.0 and sets Milestone 4 (parent §3.2, FR-06 to FR-10) between the core-crate split (M1, done) and the editing session (M5). This SP-spec details M4 only.

### 1.1 Current state (from the code assessment)

- **Content model.** `markdown.rs` (91 lines) is a prose-only escape codec, not a document model. `decode` rejects any source whose re-encoding differs (`UnsupportedText`), and `Library::load` decodes every chapter eagerly. One chapter containing `# Heading`, `*x*` or a hand edit therefore makes the whole book unloadable, and the same rejection maps to `CorruptJournal` when a journal holds such text. Emphasis, scenes, notes, anchors, placeholders and Darlings do not exist in the model. `manuscript.rs` is `Vec<ChapterText { id, prose: String }>` with scalar-offset positions; `Manuscript::new` validates by encoding every chapter, and `EditingSession` rebuilds it before each action.
- **Format.** Only `Manifest.schema_version` is versioned (single equality check, `deny_unknown_fields`); chapter files and sidecars have no version. There are no sidecar files.
- **Journal.** `Intent` is a struct of optional sections with an `if`-chain in `preflight` and `replay`, tied to chapter files; `journal.rs` is about 1,300 lines. Interruption is tested per operation but there is no fault-injection mechanism, and no test covers interruption during staging, clearing or manifest commit, orphan temp files, or a conflict that keeps both versions.
- **Conflicts and listing.** `Error::Conflict` means two things (external change; diverged recovery destination). `recover_pending` returns `bool`, and a diverged destination leaves the book permanently blocked. `Library::list` aborts on the first damaged book, and existing storage tests (near `storage.rs` lines 590 and 627) assert that behaviour. `ui.rs:76` collapses `has_pending_save` errors.
- **Consumers.** The GTK application uses the single-chapter `Library::save` and `prose()` path and does not use `EditingSession` or `Manuscript`. Public manifest fields are used at about 40 sites. Existing tests: `markdown.rs` 2, `manuscript.rs` 6, `journal.rs` 19, `storage.rs` 15 (counted, not executed).

### 1.2 Problem

Authors' words must survive any interruption, any hand edit and any content Stesura does not yet understand (vision P2, P3, P6; decision D1). Today an unfamiliar byte can lock a whole book, one damaged book hides the library, and a recovery conflict is a dead end. Building the editing session (M5), notes, placeholders and Darlings (M7) and the editor on this base would rework offsets, history and the journal later (parent risk R-04), and adding sidecar files one by one would multiply crash states (R-13). The format must therefore be frozen and versioned now, while no real writing exists and migration is not needed (D-08).

### 1.3 Who is affected

The author, on every load, autosave and recovery (every session), and downstream milestones M5 to M7, which consume the model, the offset rules and the journal. The owner must approve the format ADR (parent OQ-19) before M5 starts.

### 1.4 Scope boundary

**In scope**
- Typed document model, Markdown grammar and serialiser in the GTK-free core, with total decoding and byte-exact preservation of unsupported content (parent FR-06, FR-07).
- Format versioning of the manifest and sidecars, the frozen offset semantics and the ADR recording format and sidecar layout (MC-03).
- Generalisation of the journal to any set of files, including sidecars, with fault injection at every step and migration of existing operations to it (parent FR-08).
- External-change refusal and recovery conflicts that keep both versions; typed recovery outcome (parent FR-09).
- Library listing that survives damaged books, with typed damage reasons (parent FR-10).
- The minimal application change required by the new core API: the library listing and recovery messages.

**Out of scope**
- Any migration of data written by current builds (D-08).
- Changes to `EditingSession` public signatures, its history, grouping and flush policy (M5), and the `String` projection it uses.
- Editor, sheets, chapter-boundary key rules, banner-based save-failure UX and any other GTK editing change (M6); the application keeps its single-chapter path.
- Creation UI for notes, placeholders, anchors and Darlings, and any reader of their sidecars beyond the model and journal (M7).
- Gettext catalogs and the feature registry (M2); experiments (M3).
- Footnote, LitRPG and screenplay syntax creation: they only have to be preserved (parent OQ-19, MOD-05).
- Lists, tables, links and images in the manuscript: not creatable (vision NG4) but preserved when present in a file.
- Snapshots, backups, import and export, concurrent-process locking beyond the existing per-book lock.

### 1.5 Vision alignment

Aligned with the vision: P2 (no word lost), P3 (files readable in a text editor), P6 (nothing hidden when a feature is off), D1 (data safety first), NG4 (existing lists, tables and links are preserved) and B2 (sidecars arrive with their modules). No non-goal is violated. Constraint: no sync, account or network behaviour is introduced.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | The core provides a typed document model whose block nodes cover chapter title, body paragraph, scene break, poetry paragraph and flush paragraph. (parent FR-06) | Must |
| FR-02 | The core provides typed inline nodes for emphasis, underline, strike, placeholder and anchor within a paragraph. (parent FR-06) | Must |
| FR-03 | The core provides typed note and Darling records, stored as versioned sidecar content, each with a stable UUID. (parent FR-06) | Must |
| FR-04 | Every chapter, scene break, placeholder, anchor, note and Darling keeps the same stable UUID across edits, save and reload. (parent FR-06) | Must |
| FR-05 | Serialising a model and parsing the result yields an equal model for every modelled element. (parent FR-06) | Must |
| FR-06 | Parsing is total over valid UTF-8, and serialising the parse of any source reproduces that source byte for byte. (parent FR-07) | Must |
| FR-07 | Content the model does not support is held in a typed unknown node with its raw bytes, and loading a chapter never fails because of its content. (parent FR-07) | Must |
| FR-08 | An edit that would split or alter an unknown node or an atomic node is refused with a fieldless typed error and leaves the document unchanged. (parent FR-07) | Must |
| FR-09 | Loading a book and saving it without edits leaves every book file byte-identical on disk. (parent FR-07) | Must |
| FR-10 | The model defines offsets as Unicode scalar positions over visible text with markup excluded and the virtual newline between chapters, with a documented mapping to nodes. (parent FR-06) | Must |
| FR-11 | The manifest and every sidecar carry an explicit format version, and a book with a newer version is refused with a typed unsupported-version error before any file is modified. (parent FR-06) | Must |
| FR-12 | The format grammar, identifiers, version rules, offset semantics and sidecar layout are recorded in an ADR in `DEVELOPMENT.md` with status Proposed until the owner approves it. (parent FR-06) | Must |
| FR-13 | A single typed journal operation describes writes to chapter, manifest and sidecar files, and replaying it any number of times yields the same final state. (parent FR-08) | Must |
| FR-14 | Sidecar file locations derive only from a validated book UUID and a typed sidecar kind, never from user-supplied text. (parent FR-08) | Must |
| FR-15 | Text batch save, chapter append, split, merge, delete, restore and metadata change run through the generalised journal with unchanged observable results. (parent FR-08) | Must |
| FR-16 | The core provides a test-only mechanism that makes a journal operation fail at each numbered step: staging, every destination write, manifest commit and clearing. (parent FR-08) | Must |
| FR-17 | After a failure at any journal step, recovery leaves a book that loads and contains every word that was flushed before the failure. (parent FR-08) | Must |
| FR-18 | Orphan temporary files left by an interrupted write are ignored by listing and loading and are never deleted or read as book content. (parent FR-08) | Should |
| FR-18 | A stray `.tmp*` entry that is a directory or a symlink inside a book, and a temp file left by an injected `WriteStaged` fault | the library is listed, the book is loaded and recovery runs | listing and loading succeed, the entry and the temp file are not read, modified or deleted, and the book is never reported as damaged because of them |  |
| FR-19 | The caller baseline for a book includes the bytes of every sidecar read, so an external change to a sidecar is detected before a mutation. (parent FR-09) | Must |
| FR-20 | A mutation on a book that changed on disk since it was opened is refused with a typed external-change error that is distinct from any recovery outcome, and no file is modified. (parent FR-09) | Must |
| FR-21 | When a recovered write meets a diverged destination, recovery keeps the on-disk version, stores the intended version as a retained copy inside the book, clears the intent and leaves the book openable. (parent FR-09) | Must |
| FR-22 | Recovery returns a typed outcome that distinguishes nothing pending, replayed and kept both versions with the number of retained copies. (parent FR-09) | Must |
| FR-23 | The core enumerates retained copies of a book, and no later core operation deletes or overwrites one. (parent FR-09) | Must |
| FR-24 | Listing the library returns every healthy book together with a typed entry for each damaged book, and one damaged book never makes the listing fail. (parent FR-10) | Must |
| FR-25 | Each damaged entry names its book directory identifier and a fieldless typed reason that distinguishes unreadable manifest, invalid manifest and unsupported version. (parent FR-10) | Must |
| FR-26 | A book with a pending intent is listed as recoverable, distinct from a damaged book, and its recovery can be started from the listing. (parent FR-10) | Must |
| FR-27 | The application lists damaged and recoverable books as non-openable entries and reports the recovery outcome, with an English and Italian message chosen from the typed variant. (parent FR-10) | Must |
| FR-28 | The existing single-chapter save path and the `EditingSession` public signatures keep working for books of one chapter. (parent FR-06) | Must |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Reliability | No word is lost under interruption, external change, damage or unsupported content (parent NFR-03; vision P2, D1). | Fault injection passes for 100 % of (operation type, journal step) pairs; 0 words lost in conflict, damaged-book and round-trip tests; 0 silent drops of unsupported content. |
| NFR-02 | Verifiability | Round-trip laws are proven by repeatable tests (MC-01). | Seeded generator with a fixed seed runs at least 10,000 cases per law (model round trip, byte-exact source round trip); exhaustive enumeration of all strings of length up to 4 over at least 20 hostile characters; at least 1 golden fixture per modelled element and per preserved foreign syntax; whole property suite under 60 s on CI. |
| NFR-03 | Performance | Parsing and serialising stay cheap enough for M5 to build on (risk R-02, parent NFR-01 and NFR-02). [ASSUMED] | Parse plus serialise of a synthetic 150,000-word, 100-chapter book in at most 500 ms on the release profile; model construction performs 0 re-encodes of unchanged chapters; hardware and results recorded in `DEVELOPMENT.md`. |
| NFR-04 | Memory | A heavier model must not make Undo history unaffordable (assessment concern on clone cost). [ASSUMED] | Memory of one model clone on the 150,000-word fixture is at most 1.5 times that of the pre-M4 `String` representation, measured and recorded. |
| NFR-05 | Maintainability | TDD, module ownership and complexity rules of AGENTS.md section 2 (parent NFR-07). | `cargo test --locked --no-default-features`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo fmt --all -- --check` all exit 0 on the candidate commit; no source file exceeds 500 aggregate cyclomatic complexity; parser, serialiser, model and offset index are separate files; `journal.rs` is split so that no file in `storage/` exceeds 800 lines. [ASSUMED] The 800-line figure is a target set here. |
| NFR-06 | Test integrity | Existing assertions are not weakened (AGENTS.md section 2). | Every pre-M4 test is kept or rewritten with an equal or stronger assertion; each deliberate contract change is listed in the PR; core test count does not decrease except by documented merges. |
| NFR-07 | Dependencies | Offline, audited builds (parent NFR-08, NFR-09). | 0 packages added to `Cargo.lock`; property tests use an in-tree generator; adding any crate requires recorded owner approval. |
| NFR-08 | Error hygiene | Typed fieldless errors with no paths or parser text (parent FR-02). | Every new `Error` variant has no `String` or `PathBuf` payload; a test asserts its message contains no path separator; `Error` stays exhaustive (no `#[non_exhaustive]`). |
| NFR-09 | Portability | The core stays GTK-free (parent FR-01, PORT-01). | `cargo build --locked --no-default-features` succeeds and `cargo tree --no-default-features` lists 0 GTK, GIO or GLib packages. |
| NFR-10 | Documentation | Public APIs are documented (AGENTS.md section 2.1). | 100 % of new public items carry Rustdoc, with `# Errors` where fallible; `cargo doc --no-deps` reports 0 warnings for new modules. |
| NFR-11 | Accessibility and flow | The listing and recovery messages cause no interruption (parent NFR-04, NFR-05). | Damaged and recoverable rows are keyboard-reachable with an accessible name and a text state; 0 new modal dialogs and 0 focus changes while the author is in a book. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

**Design decisions taken in this section** (each is restated in the ADR draft, §5.4, for owner approval under parent OQ-19):

- **AD-01 Canonical-or-unknown parsing (refines OQ-01).** A source construct becomes a typed node only when its bytes are exactly the canonical serialisation of that node. Every other byte run becomes an `Unknown` node that holds the raw text. `serialise(parse(s)) == s` then holds for every valid UTF-8 `s` by construction (FR-06), typed nodes carry no raw spans (lighter clones, NFR-04), and model equality is purely semantic (FR-05). OQ-01 assumed raw spans on every node; this design needs them only on unknown nodes.
- **AD-02 Visible-text offsets (confirms OQ-02).** Editor-facing offsets count Unicode scalar values of visible text. Blocks are separated by one `\n`, an atomic node (scene break, anchor, placeholder, unknown block) occupies exactly one U+FFFC OBJECT REPLACEMENT CHARACTER (the scalar a `GtkTextChildAnchor` occupies in a `GtkTextBuffer`), an unknown inline contributes its raw text as read-only characters, markup contributes nothing, and the chapter title (canonical in the manifest, parent §5.1) contributes nothing. Chapters are joined by the existing virtual newline.
- **AD-03 One format version.** Every TOML file of a book (manifest, sidecars, deleted-chapter archive, journal intent, retained-copy record) carries `schema_version = 2`. Chapter, note and Darling bodies are plain Markdown with no in-file marker; their grammar is the one of the manifest's version. Any other version is refused with `UnsupportedVersion` before any write (FR-11). Version 1 is not migrated (D-08).
- **AD-04 Identifiers in the text, records in sidecars (refines OQ-03).** Scene breaks, anchors and placeholders carry their UUID in the chapter text, using Pandoc attribute syntax. Records that are not text (placeholder text, note and Darling metadata) live in versioned sidecars keyed by those UUIDs. A sidecar path is derived only from the book UUID, a typed `BookFile` kind and, for bodies, a record UUID (FR-14).
- **AD-05 One journal operation shape (FR-13, FR-15).** An intent is an `OperationKind` tag plus an ordered list of `FileWrite { file: BookFile, before: Option<String>, after: Option<String> }` with the manifest write last. Replay is one generic, idempotent algorithm. A per-kind validator, reached by an exhaustive `match`, re-checks the invariants the builder established (text conservation for split and merge, archive content for delete and restore), so a tampered intent is still refused with `CorruptJournal`.
- **AD-06 Classify, then act (FR-21).** Recovery first classifies every write as applied, pending or diverged, without writing. With no divergence it applies the pending writes. With any divergence it applies nothing, copies the intended bytes of every write into `conflicts/<intent-uuid>/`, records them, clears the intent and returns `KeptBoth`. The on-disk manifest is always one that existed before or after the operation, and no operation removes a chapter file that a manifest references, so the book stays openable.
- **AD-07 Per-book classification (FR-24 to FR-26).** Listing classifies every UUID-named book directory independently. Only a failure of the `books/` directory itself fails the call.
- **AD-08 Test-only fault points (FR-16).** Typed fault points are reached with a visible `fault::reach(FaultPoint::…)?` at each durable step. Under `cfg(test)` a thread-local plan can make the k-th point fail. In other builds the function is an empty `Ok(())` and the module is private.
- **AD-09 Parse once, share chapters.** `Library::load` parses each chapter once and keeps it in `OpenedBook` as `Arc<ChapterDocument>`. `Manuscript` clones the `Arc`s, and an edit uses `Arc::make_mut` on the chapter it touches. Unchanged chapters are never re-parsed or re-serialised (NFR-03), and a history entry costs one pointer per unchanged chapter (NFR-04).
- **AD-10 The legacy single-chapter path stays fail-closed (FR-28).** `OpenedBook::prose` and `chapter_prose` return the visible text only for a chapter that is plain prose (body paragraphs of unmarked text). Otherwise they return `ProtectedContent`, so the current `GtkTextView` editor never shows U+FFFC or loses markup. For plain-prose books, behaviour is the same as before M4.

### 4.1 Components involved

<!-- Which existing components are touched? Which new ones are introduced? -->

Core paths are relative to `crates/stesura-core/src/`, application paths to `src/`. Each new file is a distinct responsibility (AGENTS.md §2.2). Parser, serialiser, model and offset index are separate files (NFR-05).

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `document.rs` | New | Module root: re-exports, Rustdoc for the offset semantics (FR-10) and the model invariants. No logic. |
| `document/model.rs` | New | `Body`, `ChapterDocument`, `Block`, `Paragraph`, `ParagraphStyle`, `Inline`, `Mark`, `UnknownBlock`, `UnknownInline`, `LineEnding` and the identifier newtypes. Validating constructors make ambiguous states unrepresentable (FR-01, FR-02, FR-04, FR-05). |
| `document/records.rs` | New | `PlaceholderRecord`, `Note`, `NoteTarget`, `Darling`, `DarlingOrigin` (FR-03). |
| `document/book.rs` | New | `BookDocument`: chapters plus records, identifier uniqueness across the book, demotion of duplicate in-text identifiers to unknown nodes (FR-04). |
| `document/offsets.rs` | New | Visible text and `OffsetIndex` (prefix sums per block, `O(log n)` lookup), mapping offset to `Locus` and back (FR-10). |
| `document/edit.rs` | New | `ChapterDocument::replace` and the protected-node rule (FR-08). |
| `markdown.rs` | Existing, rewritten | Module root of the grammar: `parse_body`, `serialise_body`, `parse_chapter`, `serialise_chapter`. `encode` and `decode` are removed. |
| `markdown/parse.rs` | New | Total parser: block classifier, then inline scanner, with non-canonical runs kept as unknown nodes (FR-06, FR-07). |
| `markdown/serialise.rs` | New | Canonical serialiser; infallible for any valid model (FR-05). |
| `markdown/escape.rs` | New | The single escape table (§5.2.3), used by both the serialiser and the parser's canonicality check. |
| `testing.rs` (`#[cfg(test)]`) | New | Seeded xorshift generator, hostile alphabet, exhaustive short-string enumerator. No crate added (NFR-02, NFR-07, OQ-04). |
| `crates/stesura-core/tests/golden/` | New | Golden chapter, sidecar and book fixtures, read by unit tests with `include_str!` (MC-01). |
| `manuscript.rs` | Existing, internals rewritten | Holds `Vec<Arc<ChapterDocument>>`. `project`, `replace` and `changed_chapters` run over visible text. `ChapterText` is removed. `Position`, `Span` and `Projection` are unchanged, so `EditingSession` signatures do not change. |
| `editing_session.rs`, `editing_session/projected_group.rs` | Existing, unchanged signatures | No public change (FR-28). Tests retarget `Conflict` to `ExternalChange`. |
| `error.rs` | Existing, modified | Variant changes in §5.2.6, all fieldless except `Io` (NFR-08). |
| `storage.rs` | Existing, slimmed | `Library` open, create, load, save, append, title and move entry points, and `OpenedBook`. Manifest types and listing move out. |
| `storage/manifest.rs` | New (moved) | `Manifest`, `Book`, `Chapter` (public fields kept), `BookFormat`, `ChapterKind`, the version probe and the single `Manifest::validate` used by both load and journal (review I3). |
| `storage/book_file.rs` | New | `BookFile` and its only path derivation (FR-14). Regular-file reads with the error mapping of §5.1.6. |
| `storage/baseline.rs` | New | `Baseline`: bytes, or absence, of every file a load read, and `verify`, which returns `ExternalChange` (FR-19, FR-20). |
| `storage/sidecar.rs` | New | TOML schemas of `annotations.toml`, `notes/index.toml` and `darlings/index.toml`, version probe first, and mapping to records (FR-03, FR-11). |
| `storage/listing.rs` | New | `LibraryListing`, `ListedBook`, `BookState`, `DamagedBook`, `DamageReason`, `Library::list` (FR-24 to FR-26). |
| `storage/journal.rs` | Existing, rewritten | `Intent`, `OperationKind`, `FileWrite`, the stage, apply and clear orchestration, `recover_pending` returning `RecoveryOutcome`, `save_manuscript`, `save_document`. |
| `storage/journal/lock.rs` | New (moved) | `lock_book`, unchanged behaviour. |
| `storage/journal/record.rs` | New (moved) | Intent TOML read, stage (no-clobber) and clear, and structural validation of the record. |
| `storage/journal/replay.rs` | New | Classification (applied, pending, diverged) and application of `FileWrite`s. |
| `storage/journal/retained.rs` | New | `conflicts/` layout, retained-copy write (no-clobber), `retained_copies`, `read_retained` (FR-21, FR-23). |
| `storage/journal/fault.rs` | New | `FaultPoint` and the test-only plan (FR-16). |
| `storage/journal/text_save.rs`, `storage/journal/append.rs` | New (moved from `journal.rs`) | Builders and validators for `OperationKind::Text`, `Document` and `Append`. |
| `storage/journal/merge_change.rs` | Existing, modified | Now owns split and merge builders and validators as well as the reversible commands (review I5: co-location). |
| `storage/journal/deletion.rs` | Existing, modified | Delete and restore builders and validators over `FileWrite`. |
| `storage/metadata_change.rs` | Existing, modified | Rename and reorder become `OperationKind::Metadata` intents (FR-15). |
| `src/ui.rs` | Existing, modified | `refresh_library` consumes `LibraryListing`. `recover_selected` matches `RecoveryOutcome` exhaustively. The `has_pending_save` collapse at line 76 is removed. |
| `src/ui/library_text.rs` | New | English and Italian `tr()` pairs for `DamageReason` and `RecoveryOutcome` (FR-27, OQ-10). |
| `src/ui/error_text.rs` | Existing, modified | Messages for the new and renamed `Error` variants. |
| `src/ui/failure_smoke.rs`, `src/ui/projected_group_smoke.rs` | Existing, modified | Smoke flows for the damaged and recoverable rows and the typed recovery outcome. |
| Library list surface (current `gtk::Box` of `gtk::Button` rows) | Existing, modified | Healthy and recoverable rows stay buttons. A damaged row is a focusable, non-activatable `gtk::Label` row. The canon Bookshelf (bible §6.6) is not built in M4. |
| `DEVELOPMENT.md` | Existing, modified | ADR-15 (status Proposed, §5.4) and the M4 checkpoint (FR-12, MC-03). |

<!-- CANON GAP: docs/canon/ui-design-bible.md has no component or state vocabulary for library rows that cannot be opened (damaged) or need recovery. M4 keeps the pre-canon list surface; bible §6.6 Bookshelf, §6.8 AdwBanner and §6.4 "Kept as in the file" arrive with M5/M6 (OQ-14). -->

### 4.2 Component interactions

**Module dependencies.** Arrows point from user to provider. The core never depends on the application, and `document` depends on neither `storage` nor `markdown`.

```mermaid
flowchart LR
    subgraph app["stesura application (src/)"]
        UI["ui.rs library and recovery"]
        LT["ui/library_text.rs"]
        ET["ui/error_text.rs"]
    end
    subgraph core["stesura-core (GTK-free)"]
        ES["editing_session"]
        MS["manuscript"]
        DOC["document: model, records, book, offsets, edit"]
        MD["markdown: parse, serialise, escape"]
        ST["storage: Library, manifest, listing, baseline, book_file, sidecar"]
        JR["storage/journal: record, replay, retained, lock, fault, operations"]
    end
    UI --> ST
    UI --> ES
    UI --> LT
    UI --> ET
    ES --> MS
    ES --> ST
    MS --> DOC
    MD --> DOC
    ST --> MD
    ST --> DOC
    ST --> JR
    JR --> MD
```

**Load and baseline (FR-06, FR-07, FR-11, FR-19).**

```mermaid
sequenceDiagram
    participant C as Caller
    participant L as Library
    participant BF as book_file
    participant MF as manifest
    participant P as markdown parse
    participant SC as sidecar
    participant BD as BookDocument
    C->>L: load(id)
    L->>L: lock_book and require_no_pending
    L->>BF: read BookFile Manifest
    BF-->>L: bytes or InvalidEncoding or Io
    L->>MF: probe schema_version then validate
    MF-->>L: Manifest or UnsupportedVersion or InvalidBook
    loop each chapter in manifest order
        L->>BF: read BookFile Chapter
        L->>P: parse_chapter(id, title, source)
        P-->>L: ChapterDocument (total, never fails)
    end
    L->>SC: read annotations, notes and darlings indexes and bodies
    SC-->>L: records or absent or UnsupportedVersion or InvalidSidecar
    L->>BD: assemble chapters and records
    BD-->>L: duplicates demoted to unknown nodes
    L-->>C: OpenedBook with BookDocument and Baseline
```

**Journaled operation, interruption and recovery with both versions kept (FR-13, FR-16, FR-17, FR-21, FR-22).**

```mermaid
sequenceDiagram
    participant C as Caller
    participant L as Library
    participant J as journal
    participant R as replay
    participant RT as retained
    participant D as Book directory
    C->>L: split_chapter(opened, id, offset)
    L->>L: lock_book then Baseline verify
    L->>J: build Intent Split with FileWrites, manifest last
    J->>J: validate per OperationKind
    J->>D: stage .pending-save.toml (no clobber)
    Note over J,D: FaultPoint IntentStaged
    loop each FileWrite i
        J->>D: write temp next to destination
        Note over J,D: FaultPoint WriteStaged i
        J->>D: re-check before, rename, sync directory
        Note over J,D: FaultPoint WritePublished i
    end
    Note over C,D: crash, then the file is edited outside Stesura
    C->>L: recover_pending(id)
    L->>L: lock_book, probe manifest version
    L->>J: read and validate Intent
    J->>R: classify every FileWrite against disk
    alt no write diverged
        R->>D: apply pending writes in order
        J->>D: remove intent and sync
        L-->>C: Ok Replayed
    else a write diverged
        R->>RT: copy the after bytes of every write
        RT->>D: conflicts/intent-uuid/ files then record.toml
        Note over RT,D: FaultPoint RetainedWritten j, RetainedRecorded
        J->>D: remove intent and sync
        L-->>C: Ok KeptBoth with retained count
    end
```

**Library listing and recovery from the application (FR-24 to FR-27).**

```mermaid
sequenceDiagram
    participant U as ui.rs Workspace
    participant L as Library
    participant LT as library_text
    U->>L: list()
    loop each UUID-named directory in books
        L->>L: read and classify manifest
        L->>L: has_pending_save
    end
    L-->>U: LibraryListing with books and damaged entries
    U->>LT: message for each DamageReason
    U->>U: openable rows as buttons, recoverable rows offer recovery, damaged rows as focusable labels
    U->>L: recover_pending(id) from a recoverable row
    L-->>U: RecoveryOutcome or Error
    U->>LT: message for the outcome variant
    U->>U: refresh_library and show text in library_status
```

### 4.3 Data flow

1. **Load.** `Library::load` takes the book lock and refuses a pending intent. It reads `book.toml` as a regular UTF-8 file, probes `schema_version` before strict parsing (so a newer manifest with unknown fields is `UnsupportedVersion`, not `InvalidBook`) and runs `Manifest::validate`. For each chapter it reads the bytes, which go into the `Baseline`, and calls the total `markdown::parse_chapter`. Sidecars are read if present (absence is recorded in the `Baseline` too). `BookDocument::assemble` demotes any later duplicate identifier to an unknown node. The result is an `OpenedBook` holding the manifest, the `BookDocument` and the `Baseline`.
2. **Projection and edit.** `Manuscript::from_book` clones the chapter `Arc`s. `project` concatenates each chapter's visible text with the virtual newline. `replace` resolves both positions through each chapter's `OffsetIndex`, refuses edits that touch protected nodes (§5.1.3) and copies only the chapters it changes (`Arc::make_mut`).
3. **Save.** `save_manuscript` (text) and `save_document` (text and records) verify the `Baseline` and serialise only chapters that are not `Arc::ptr_eq` with the baseline document, plus changed sidecars. Bytes equal to the baseline produce no write (FR-09). The changed files become one `Intent`, which is staged, applied in order with the manifest last, and cleared. The `Baseline` and `BookDocument` are updated only after the intent is cleared.
4. **Single-chapter save (application).** `Library::save(prose)` requires a plain-prose chapter, builds body paragraphs from `prose.split('\n')`, serialises them and compares the result with the baseline bytes. If they differ it writes the one chapter file atomically, as today. This path is not journaled, because it is a single atomic rename, and it is not in the FR-15 list.
5. **Recovery.** `recover_pending` classifies before it writes (AD-06) and returns `NothingPending`, `Replayed` or `KeptBoth { retained }`.
6. **Listing.** `list` reads only each manifest and the presence of each intent. It never reads chapters or sidecars, never takes a lock and never writes.

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

Stesura has no network endpoints. The contracts are the public Rust API of `stesura-core` (5.1) and the on-disk format (5.2). Every fallible function returns `stesura_core::Result<T>`. Every error is a fieldless `Error` variant except `Io`, and no variant carries a path or parser text (NFR-08). Each function lists its error cases. "Nothing modified" means no file in the book directory changes.

### 5.1 New or changed API endpoints

<!-- Contract-first: define before implementation. -->

#### 5.1.1 Document model (`document`, new)

```rust
// Identifiers: Copy, Eq, Ord, Hash, Debug. new() draws a v4 UUID.
pub struct SceneId(Uuid);  pub struct AnchorId(Uuid);  pub struct PlaceholderId(Uuid);
pub struct NoteId(Uuid);   pub struct DarlingId(Uuid);
impl SceneId { pub fn new() -> Self; pub fn from_uuid(id: Uuid) -> Self; pub fn uuid(self) -> Uuid }
// (same three functions on every identifier type)

pub enum LineEnding { None, Newline }               // a single final "\n" after the last block
pub enum ParagraphStyle { Body, Poetry, Flush }     // FR-01
pub enum Mark { Emphasis, Underline, Strike }       // FR-02

pub enum Inline {
    Text(String),                  // non-empty, no reserved character
    Marked(Mark, Vec<Inline>),
    Placeholder(PlaceholderId),    // atomic, one U+FFFC
    Anchor(AnchorId),              // atomic, one U+FFFC
    Unknown(UnknownInline),        // raw source, read-only
}
pub enum Block {
    Paragraph(Paragraph),
    SceneBreak(SceneId),           // atomic, one U+FFFC
    Unknown(UnknownBlock),         // raw source, atomic, one U+FFFC
}
pub struct UnknownInline { /* raw: String */ }  pub fn raw(&self) -> &str  // only the parser constructs one
pub struct UnknownBlock  { /* raw: String */ }  pub fn raw(&self) -> &str  // only the parser constructs one

pub struct Paragraph { /* style, content */ }
impl Paragraph {
    /// # Errors
    /// UnsupportedText: a Text holds '\n', '\r', NUL or U+FFFC.
    /// InvalidDocument: empty Text, adjacent Text siblings, empty Marked, a Marked whose
    ///   visible text starts or ends with a space or tab, the same Mark nested in itself,
    ///   or two adjacent Marked siblings with the same Mark.
    pub fn new(style: ParagraphStyle, content: Vec<Inline>) -> Result<Self>;
    pub fn style(&self) -> ParagraphStyle;
    pub fn content(&self) -> &[Inline];
}

pub struct Body { /* blocks: Vec<Block> (at least one), ending: LineEnding */ }
impl Body {
    /// # Errors
    /// InvalidDocument: no block, or ending Newline after a final empty body paragraph
    ///   (that state would serialise like a different one).
    /// DuplicateIdentifier: a SceneId, AnchorId or PlaceholderId occurs twice.
    pub fn new(blocks: Vec<Block>, ending: LineEnding) -> Result<Self>;
    pub fn blocks(&self) -> &[Block];
    pub fn ending(&self) -> LineEnding;
    pub fn visible_text(&self) -> String;         // FR-10, see 5.2.4
    pub fn offsets(&self) -> OffsetIndex;
    pub fn is_plain_prose(&self) -> bool;         // only Body paragraphs of unmarked Text
}

pub struct ChapterDocument { /* id: Uuid, title: Option<String>, body: Body */ }
impl ChapterDocument {
    pub fn new(id: Uuid, title: Option<String>, body: Body) -> Self;  // title mirrors the manifest
    pub fn id(&self) -> Uuid;
    pub fn title(&self) -> Option<&str>;          // FR-01 chapter title node, 0 offsets
    pub fn body(&self) -> &Body;
    /// Replace the visible-text range with plain text. A '\n' in the replacement
    /// splits the paragraph; new paragraphs keep the style of the split one.
    /// Inserted text takes the marks of the typed character before it in the same
    /// paragraph (none at paragraph start). Returns the caret offset after the insertion.
    /// # Errors (nothing changes on error)
    /// InvalidLocation: range reversed or past the end.
    /// UnsupportedText: replacement holds '\r', NUL or U+FFFC.
    /// ProtectedContent: the range intersects an unknown node (inline or block) other than
    ///   at its boundary; or it removes a block separator next to an atomic block that the
    ///   range does not cover whole. Covering an atomic node whole removes it (FR-08).
    pub fn replace(&mut self, range: Range<usize>, replacement: &str) -> Result<usize>;
}

pub struct OffsetIndex { /* prefix sums per block */ }
pub struct Locus { pub block: usize, pub path: Vec<usize>, pub inner: usize }
// path: inline indices from the paragraph root to a Text, atomic or Unknown leaf (empty for
// a non-paragraph block or an empty paragraph); inner: scalar offset inside that leaf
// (0 for an atomic leaf).
impl OffsetIndex {
    pub fn len(&self) -> usize;
    /// # Errors  InvalidLocation: offset > len.
    pub fn locate(&self, offset: usize) -> Result<Locus>;
    /// # Errors  InvalidLocation: the locus names no leaf or inner exceeds it.
    pub fn offset_of(&self, locus: &Locus) -> Result<usize>;
}
```

#### 5.1.2 Records and the book document (`document::records`, `document::book`, new)

```rust
pub struct PlaceholderRecord { /* id, text, resolved */ }
impl PlaceholderRecord {
    /// # Errors  UnsupportedText: text holds '\r' or NUL.
    pub fn new(id: PlaceholderId, text: String, resolved: bool) -> Result<Self>;
    pub fn id(&self) -> PlaceholderId; pub fn text(&self) -> &str; pub fn resolved(&self) -> bool;
}
pub enum NoteTarget { Book, Chapter(Uuid), Anchor(AnchorId) }
pub struct Note    { pub id: NoteId,    pub target: NoteTarget,             pub body: Body }
pub struct DarlingOrigin { pub chapter: Uuid, pub anchor: Option<AnchorId> }
pub struct Darling { pub id: DarlingId, pub origin: Option<DarlingOrigin>, pub body: Body }

pub struct BookDocument { /* chapters: Vec<Arc<ChapterDocument>>, placeholders, notes, darlings */ }
impl BookDocument {
    /// Programmatic construction.
    /// # Errors
    /// InvalidBook: no chapter, or a repeated chapter ID.
    /// DuplicateIdentifier: an in-text ID, NoteId or DarlingId occurs twice anywhere in the book.
    pub fn new(chapters: Vec<ChapterDocument>, placeholders: Vec<PlaceholderRecord>,
               notes: Vec<Note>, darlings: Vec<Darling>) -> Result<Self>;
    pub fn chapters(&self) -> impl Iterator<Item = &ChapterDocument>;
    pub fn chapter_mut(&mut self, id: Uuid) -> Option<&mut ChapterDocument>; // Arc::make_mut
    pub fn placeholders(&self) -> &[PlaceholderRecord];
    pub fn notes(&self) -> &[Note];
    pub fn darlings(&self) -> &[Darling];
    pub fn set_placeholders(&mut self, v: Vec<PlaceholderRecord>) -> Result<()>; // DuplicateIdentifier
    pub fn set_notes(&mut self, v: Vec<Note>) -> Result<()>;                     // DuplicateIdentifier
    pub fn set_darlings(&mut self, v: Vec<Darling>) -> Result<()>;               // DuplicateIdentifier
}
// pub(crate) fn assemble(...) -> BookDocument : the infallible loader path. The first
// occurrence of an in-text ID in reading order (chapters in manifest order, then note
// bodies in index order, then Darling bodies in index order) stays typed. Later ones are
// demoted to Unknown nodes with identical bytes. Duplicate record IDs in a sidecar are an
// InvalidSidecar error at load time, not demoted.
```

Records do not have to match the text: a placeholder record without an in-text placeholder, or the reverse, is loaded and kept unchanged. Reconciling them is M7's job (OQ-15).

#### 5.1.3 Grammar entry points (`markdown`, rewritten)

```rust
pub fn parse_body(source: &str) -> Body;              // total: never fails on valid UTF-8 (FR-06)
pub fn serialise_body(body: &Body) -> String;         // infallible
pub fn parse_chapter(id: Uuid, title: Option<String>, source: &str) -> ChapterDocument;
pub fn serialise_chapter(chapter: &ChapterDocument) -> String;  // the title is not serialised
// Laws, proven by the FR-05 and FR-06 tests:
//   serialise_body(&parse_body(s)) == s        for every s: &str
//   parse_body(&serialise_body(b))  == b       for every valid b: Body
- pub fn encode(text: &str) -> Result<String>   // removed (breaking; callers migrated)
- pub fn decode(source: &str) -> Result<String> // removed (breaking; callers migrated)
```

#### 5.1.4 Manuscript (`manuscript`, changed internals)

```rust
- pub struct ChapterText { pub id: Uuid, pub prose: String }      // removed
~ pub fn new(chapters: Vec<ChapterDocument>) -> Result<Manuscript>  // was Vec<ChapterText>
      // Errors: InvalidBook (empty, repeated chapter ID), DuplicateIdentifier
~ pub fn chapters(&self) -> impl Iterator<Item = &ChapterDocument> // was &[ChapterText]
= pub fn from_book(book: &OpenedBook) -> Result<Manuscript>        // clones Arcs, does not parse
= pub fn project(&self) -> Projection                              // visible text (5.2.4)
~ pub fn replace(&mut self, start: Position, end: Position, replacement: &str) -> Result<Position>
      // Same signature and cross-chapter policy: the first chapter receives the text, middle
      // chapters are emptied, the last is cut. Each chapter step uses ChapterDocument::replace.
      // Errors: InvalidLocation, UnsupportedText, ProtectedContent (now including a middle
      // chapter that holds an unknown block). Nothing changes on error.
~ pub fn changed_chapters<'a>(&'a self, baseline: &Self) -> Result<Vec<&'a ChapterDocument>>
      // InvalidStructuralEdit if chapter IDs or order differ
= Position, Span, Projection, Projection::position, Projection::offset   // unchanged
```

`EditingSession` and `ProjectedGroup` have no signature change (FR-28). Their errors gain `ProtectedContent` and rename `Conflict` to `ExternalChange`. Any error from a write still invalidates the session, including an `ExternalChange` found before anything is written (see EC-33).

#### 5.1.5 Storage (`storage`)

```rust
// ---- listing (storage/listing.rs, new) -----------------------------------------
pub struct LibraryListing { pub books: Vec<ListedBook>, pub damaged: Vec<DamagedBook> }
    // books sorted by lowercase title then ID (as today); damaged sorted by ID
pub struct ListedBook { pub manifest: Manifest, pub state: BookState }
pub enum BookState { Openable, RecoveryPending }                   // FR-26
pub struct DamagedBook { pub id: Uuid, pub reason: DamageReason }  // FR-25
pub enum DamageReason {                                            // Copy, Eq, fieldless
    UnreadableManifest,  // book directory or book.toml missing, not a directory or regular
                         // file, symlinked, unreadable, or not UTF-8
    InvalidManifest,     // TOML, schema or validation failure at schema_version 2
    UnsupportedVersion,  // schema_version missing as an integer is InvalidManifest; any
                         // integer other than 2 (including 1, D-08) is this
    UntrustedJournal,    // .pending-save.toml exists but is not a regular file, or its
                         // metadata cannot be read
}
~ pub fn list(&self) -> Result<LibraryListing>         // was Result<Vec<Manifest>>
      // Errors: InvalidBook or Io only for the root or books/ directory itself.
      // Directories whose name is not a UUID (including .tmp* staging) are ignored.
      // Never takes a lock, never writes, never reads chapters or sidecars.

// ---- recovery (storage/journal.rs) -----------------------------------------------
pub enum RecoveryOutcome {                                         // FR-22
    NothingPending,
    Replayed,
    KeptBoth { retained: usize },   // >= 1: number of retained copies written
}
~ pub fn recover_pending(&self, id: Uuid) -> Result<RecoveryOutcome>  // was Result<bool>
      // Errors (intent kept, nothing modified unless stated):
      // UnsupportedVersion: manifest or intent schema_version is not 2.
      // CorruptJournal: intent not a regular file, unparsable, or failing its validator.
      // InvalidBook: a destination exists but is not a regular file.
      // ExternalChange: a retained-copy path already holds different bytes (never overwritten).
      // Io: any OS failure, including while writing retained copies (copies already written
      //     stay; the next run reuses identical ones and finishes, FR-21).
= pub fn has_pending_save(&self, id: Uuid) -> Result<bool>         // unchanged

// ---- retained copies (storage/journal/retained.rs, new) -------------------------
pub struct RetainedCopy { pub intent: Uuid, pub file: BookFile, pub reason: RetentionReason }
pub enum RetentionReason { Diverged, NotApplied, Applied }
+ pub fn retained_copies(&self, id: Uuid) -> Result<Vec<RetainedCopy>>  // FR-23
      // ordered by intent ID, then by write order. Directories without a record.toml are
      // skipped (their recovery is still pending). Errors: InvalidSidecar for a malformed
      // record, UnsupportedVersion, Io.
+ pub fn read_retained(&self, id: Uuid, copy: &RetainedCopy) -> Result<String>
      // Errors: InvalidLocation if no such copy, InvalidEncoding, Io.
// No core function deletes, moves or rewrites a retained copy.

// ---- typed files (storage/book_file.rs, new) ---------------------------------------
pub enum BookFile {                       // the only way a path inside a book is named
    Manifest, Chapter(Uuid), DeletedChapter(Uuid), Annotations,
    NotesIndex, Note(NoteId), DarlingsIndex, Darling(DarlingId),
}
// pub(crate) fn relative_path(&self) -> PathBuf : built from fixed literals and
// Uuid::hyphenated Display only (FR-14). Table in 5.2.1.

// ---- opened book and saves ------------------------------------------------------------
pub struct OpenedBook { pub manifest: Manifest, /* document: BookDocument, baseline: Baseline */ }
+ pub fn document(&self) -> &BookDocument
~ pub fn prose(&self) -> Result<String>          // + ProtectedContent if not plain prose
~ pub fn chapter_prose(&self, id: Uuid) -> Result<String>  // same, + InvalidLocation
~ pub fn load(&self, id: Uuid) -> Result<OpenedBook>
      // Errors: RecoveryRequired; InvalidBook (manifest invalid at v2, non-regular chapter);
      // UnsupportedVersion (manifest or any sidecar); InvalidSidecar; InvalidEncoding
      // (chapter, body or sidecar not UTF-8); Io. Never fails because of chapter content (FR-07).
~ pub fn save(&self, opened: &mut OpenedBook, prose: &str) -> Result<()>
~ pub fn save_chapter(&self, opened: &mut OpenedBook, id: Uuid, prose: &str) -> Result<()>
      // Same signatures. Errors: MultiChapterUnsupported (save), InvalidLocation,
      // UnsupportedText (CR, NUL, U+FFFC), ProtectedContent (stored chapter not plain prose),
      // ExternalChange, RecoveryRequired, Io. Equal bytes write nothing (FR-09).
~ pub fn append_chapter(&self, opened: &mut OpenedBook, title: Option<&str>, prose: &str) -> Result<Uuid>
~ pub fn save_manuscript(&self, opened: &mut OpenedBook, manuscript: &Manuscript) -> Result<()>
+ pub fn save_document(&self, opened: &mut OpenedBook, next: &BookDocument) -> Result<()>
      // Writes changed chapters and sidecars in one OperationKind::Document intent.
      // Errors: InvalidStructuralEdit (chapter IDs or order differ from the baseline),
      // DuplicateIdentifier, ExternalChange, RecoveryRequired, Serialization, Io.
= split_chapter, merge_chapters, delete_chapter, restore_deleted_chapter,
  set_chapter_title, move_chapter   // signatures unchanged; journaled; Conflict -> ExternalChange
      // split offset is a visible-text offset; splitting inside an unknown inline or on an
      // atomic block is ProtectedContent
```

#### 5.1.6 Read-error mapping (one place: `storage/book_file.rs`)

| Condition when reading a `BookFile` | Manifest in `load` | Manifest in `list` | Chapter or body | Sidecar or index |
|---|---|---|---|---|
| Absent | `Io(NotFound)` | `UnreadableManifest` | `Io(NotFound)` | absent, empty records |
| Symlink, directory or other non-regular file | `InvalidBook` | `UnreadableManifest` | `InvalidBook` | `InvalidSidecar` |
| Not valid UTF-8 | `InvalidEncoding` | `UnreadableManifest` | `InvalidEncoding` | `InvalidEncoding` |
| `schema_version` is an integer other than 2 | `UnsupportedVersion` | `UnsupportedVersion` | n/a | `UnsupportedVersion` |
| TOML or schema failure at version 2 | `InvalidBook` | `InvalidManifest` | n/a | `InvalidSidecar` |

#### 5.1.7 Fault injection (test-only, `storage/journal/fault.rs`)

```rust
pub(crate) enum FaultPoint {
    IntentStaged,                    // intent persisted and directory synced
    WriteStaged(usize),              // temp file beside destination i exists; destination untouched
    WritePublished(usize),           // destination i renamed (or removed) and directory synced
    ManifestStaged, ManifestPublished,   // same two points for the manifest write (always last)
    RetainedWritten(usize),          // retained copy j persisted (recovery with divergence only)
    RetainedRecorded,                // conflicts/<intent>/record.toml persisted
    IntentCleared,                   // intent removed and directory synced
}
// cfg(test): fail_at(k) arms the thread-local plan so the k-th reach() returns
// Err(io::Error::other("injected")) after that point's effect; points() reports how many
// reach() calls the last run made. cfg(not(test)): reach() is an empty Ok(()), the plan
// does not exist, nothing is public (FR-16).
pub(crate) fn reach(point: FaultPoint) -> io::Result<()>;
// Declared count for an operation with n non-manifest writes: 1 + 2n + 2 + 1 (manifest
// present) or 1 + 2n + 1 (no manifest write). Every call site is visible as
// fault::reach(FaultPoint::...)?; (AGENTS.md section 2.3).
```

### 5.2 Data model changes

<!-- Migration notes: state whether the migration is reversible,
     whether it requires backfill, and whether it causes downtime. -->

#### 5.2.1 Book directory layout (format version 2)

```
books/<book-uuid>/
  book.toml                          ~ schema_version 2; format and kind typed
  manuscript/<chapter-uuid>.md       ~ grammar 5.2.2 (no in-file version)
  annotations.toml                   + placeholder records             BookFile::Annotations
  notes/index.toml                   + note records                    BookFile::NotesIndex
  notes/<note-uuid>.md               + note body, grammar 5.2.2        BookFile::Note
  darlings/index.toml                + Darling records                 BookFile::DarlingsIndex
  darlings/<darling-uuid>.md         + Darling body, grammar 5.2.2     BookFile::Darling
  .deleted-<chapter-uuid>.toml       ~ + schema_version = 2            BookFile::DeletedChapter
  .pending-save.toml                 ~ intent v2 (5.2.5)               (journal only)
  .write-lock                        = unchanged                       (journal only)
  conflicts/<intent-uuid>/record.toml        + retained-copy record (5.2.5)
  conflicts/<intent-uuid>/<relative path>    + retained bytes, path of the BookFile mirrored
  .tmp*                              = orphan temp files: ignored, never read, never deleted
```

Every sidecar is optional; absence means no records. Its absence is part of the `Baseline`, so an external creation is an `ExternalChange`. `notes/`, `darlings/` and `conflicts/` are created on first write, after a `symlink_metadata` check that rejects a symlinked directory. This layout follows SPECIFICATION §14.1 with two deliberate differences, recorded in the ADR: note bodies are named by note UUID (`notes/<note-uuid>.md`) rather than chapter UUID, so one shape serves book, chapter and anchor notes; and `conflicts/` is new. `outline.toml`, `assets/` and `history/` are not part of M4.

#### 5.2.2 Chapter, note and Darling body grammar (format version 2)

A body is split on `"\n\n"` into segments, one segment per block. A body always has at least one block: an empty source is one empty body paragraph. If the source ends with one `"\n"` and that `"\n"` is not part of a `"\n\n"` separator, it is stripped first and recorded as `LineEnding::Newline`. Each segment is classified in this order:

```
1. Segment contains "\n" (multi-line: tables, setext headings, fenced blocks,
   hard-wrapped paragraphs, LitRPG boxes, CRLF files)          -> Unknown block
2. Segment == "*** {#s-<uuid>}"                                -> SceneBreak(SceneId)
3. Segment starts a CommonMark or extension block we do not model:
   ATX heading "#", blockquote ">", list marker "-", "+", "*" or "1." / "1)" followed by
   space or end, thematic break ("---", "___", "***", "* * *" ...), code fence (three
   backticks or "~~~"), indented code (4+ leading spaces), HTML block "<", link or footnote
   definition "[label]:" / "[^label]:", fenced div ":::"       -> Unknown block
4. Segment starts with "| " or is "|"                          -> Paragraph(Poetry), rest inline
5. Segment is "[" inline "]{.flush}" spanning the whole segment -> Paragraph(Flush)
6. Otherwise                                                   -> Paragraph(Body), whole segment inline
```

Inline grammar, canonical forms only (AD-01). Any run that does not match its canonical form is an `Unknown` inline holding the raw bytes. A recognised foreign construct (link `[t](u)`, image `![t](u)`, footnote reference `[^x]`, code span, autolink, inline HTML, strong `**x**`) is taken whole as one `Unknown` inline. Otherwise the single non-canonical character is the `Unknown` inline. Adjacent unknown runs merge.

```
Emphasis      *content*                     Mark::Emphasis   (CommonMark)
Underline     [content]{.underline}         Mark::Underline  (Pandoc bracketed span)
Strike        ~~content~~                   Mark::Strike     (GFM / Pandoc)
Placeholder   []{#p-<uuid>}                 atomic, record in annotations.toml
Anchor        []{#a-<uuid>}                 atomic, referenced by notes and Darlings
Scene break   *** {#s-<uuid>}               whole block (rule 2)
Poetry        | text                        Pandoc line block, one verse line per block
Flush         [text]{.flush}                Pandoc bracketed span over the whole paragraph
<uuid> is the lowercase hyphenated form (Uuid::hyphenated); any other spelling is Unknown.
```

Footnotes, LitRPG and screenplay syntax, lists, tables, links, images and headings are preserved as unknown nodes (OQ-09, vision NG4). They are never created or rewritten.

#### 5.2.3 Escape table (`markdown/escape.rs`, canonical text runs)

| Character in visible text | Canonical source |
|---|---|
| `\` `*` `_` `[` `]` `<` and the backtick | always backslash-escaped |
| `~`, `+` | escaped only when adjacent to the same character |
| `&` | escaped only when followed by an ASCII letter or `#` |
| At paragraph content start: `#` `>` `-` `+` `=` `\|` `:` | first character escaped |
| At paragraph content start: digits followed by `.` or `)` | the `.` or `)` is escaped |
| Leading or trailing space of a paragraph | `&#32;` |
| Tab anywhere | `&#9;` |
| `\n`, `\r`, NUL, U+FFFC | reserved: refused in model text (`UnsupportedText`); in a source they are kept by an unknown node |

Any other escape spelling (`\.`, `&#32;` between words, `&amp;`, an escaped letter) is non-canonical, so it is kept as an unknown inline and preserved byte for byte. The serialiser never escapes a character the table does not list. This replaces the current escape-everything rule (review finding 8).

#### 5.2.4 Offset semantics (FR-10, frozen)

- An offset is a Unicode scalar index into a chapter's **visible text**, matching `GtkTextIter` offsets.
- Visible text is the blocks' texts joined by one `"\n"`. A paragraph contributes the text of its `Text` leaves and the raw text of its `Unknown` inlines in order. `Marked` adds nothing. `Placeholder` and `Anchor` add one U+FFFC each. `SceneBreak` and `Unknown` blocks add one U+FFFC each. The chapter title and the `LineEnding` add nothing.
- The manuscript projection joins chapters with one virtual `"\n"` that belongs to no chapter (unchanged). An edit may not remove it.
- For a plain-prose chapter the visible text equals the pre-M4 decoded prose, so existing projection tests keep their expectations.
- Positions are `(chapter UUID, offset)`. Node identity across edits is the UUID of atomic nodes, never an offset.

#### 5.2.5 TOML schemas

```
Table / Collection: book.toml (Manifest)
~ schema_version: u32                    (1 -> 2; probed before strict parsing)
~ book.format: BookFormat ("novel")      (String -> enum; breaking for Rust callers)
~ chapters[].kind: ChapterKind ("chapter") (String -> enum; breaking for Rust callers)
= book.id, book.title, book.language, book.restart_numbering_by_part, chapters[].id,
  chapters[].title, chapters[].file       (unchanged; deny_unknown_fields kept)

Table / Collection: annotations.toml
+ schema_version: u32 = 2
+ [[placeholders]] id: Uuid, text: String, resolved: bool

Table / Collection: notes/index.toml
+ schema_version: u32 = 2
+ [[notes]] id: Uuid, target: { kind = "book" } | { kind = "chapter", id: Uuid }
                              | { kind = "anchor", id: Uuid }

Table / Collection: darlings/index.toml
+ schema_version: u32 = 2
+ [[darlings]] id: Uuid, origin: optional { chapter: Uuid, anchor: optional Uuid }

Table / Collection: .deleted-<chapter-uuid>.toml (DeletedChapter archive)
+ schema_version: u32 = 2
= chapter, index                          (unchanged)

Table / Collection: .pending-save.toml (Intent)
~ version -> schema_version: u32 = 2
+ id: Uuid                                (intent identifier; names conflicts/<id>/)
+ operation: "text" | "document" | "append" | "split" | "merge" | "delete" | "restore" | "metadata"
+ [[writes]] file: BookFile (tagged: { kind = "chapter", id = ... } ...),
             before: optional String (absent = file absent),
             after:  optional String (absent = remove the file)
- manifest, chapters, append, merge, delete, restore    (removed; replaced by writes)
  Rules: at most one write per BookFile; before != after; the Manifest write, if any, is
  last; the after manifest passes Manifest::validate; no write removes a Chapter file.

Table / Collection: conflicts/<intent-uuid>/record.toml
+ schema_version: u32 = 2
+ intent: Uuid, operation: (as above)
+ [[copies]] file: BookFile, reason: "diverged" | "not-applied" | "applied"

Migration: none. Version 1 books are listed as damaged (UnsupportedVersion) and never
           modified (D-08). Not reversible: a version 2 book is unreadable by pre-M4 builds.
Backfill:  no
Downtime:  none (local application; existing development libraries become read-only)
```

#### 5.2.6 `Error` variants (`error.rs`)

```
  Io(io::Error)                          unchanged
~ Conflict -> ExternalChange             renamed and narrowed: the disk differs from the
                                         caller's Baseline (manifest, chapter or sidecar,
                                         including a created or deleted sidecar). Never a
                                         recovery outcome (FR-20). Breaking.
~ UnsupportedText                        narrowed: text given to the model holds a reserved
                                         character. Loading never returns it (FR-07).
+ ProtectedContent                       an edit would split, alter or remove an unknown
                                         node, or alter an atomic node other than by covering
                                         it whole; or a legacy prose read hit a non-plain chapter
+ InvalidDocument                        model construction breaks a structural invariant
+ DuplicateIdentifier                    an identifier occurs twice in programmatic input
+ InvalidEncoding                        a book file is not valid UTF-8
+ UnsupportedVersion                     schema_version of a book TOML file is not 2
+ InvalidSidecar                         a sidecar or retained record is malformed or not a
                                         regular file
~ InvalidBook                            no longer covers the schema version
~ CorruptJournal                         no longer covers chapter content: an intent holds
                                         bytes, so content cannot make it untrusted
  RecoveryRequired, ReopenRequired, StaleProjection, InvalidLocation, InvalidTitle,
  MultiChapterUnsupported, InvalidStructuralEdit, Serialization      unchanged
Error stays exhaustive (no #[non_exhaustive]); src/ui/error_text.rs must word each
new variant in English and Italian for the application to compile.
```

### 5.3 Events / Messages (if applicable)

Not applicable: the core publishes no events or messages. The only ordered protocol is the journal's durable step sequence. Its ordering contract is: intent staged, then writes in intent order, with the manifest last, then retained copies (divergence only, before the record), then the record, then the intent cleared. Its idempotency contract is that replaying any prefix any number of times converges to the same final bytes (FR-13), which the fault points of 5.1.7 make testable.

### 5.4 ADR draft (deliverable for `DEVELOPMENT.md`, FR-12, MC-03, parent OQ-19)

The build records the text below in `DEVELOPMENT.md` with status **Proposed**. The owner's recorded approval changes it to **Approved** and unblocks M5. The number is the next free one after ADR-14 in `docs/SPECIFICATION.md`; check it when writing. The ADR refers to this spec for the full tables instead of copying them.

```markdown
## ADR-15 — Book format version 2: Markdown grammar, identifiers, sidecars and recovery copies (OQ-19)

Status: Proposed (2026-12-20). Approval: owner, pending. M5 does not start before approval.

Context: M4 freezes the content model before the editing session (M5) and the editor (M6)
(risks R-04, R-13). No real writing exists yet; D-08 allows a format break without migration.

Decision:
1. Format version 2 for every TOML file of a book (book.toml, annotations.toml,
   notes/index.toml, darlings/index.toml, .deleted-*.toml, .pending-save.toml,
   conflicts/*/record.toml). Any other version is refused before any write. Version 1 is
   not migrated; such books are listed as damaged and left untouched.
2. Grammar: the Pandoc-compatible subset in SP-spec M4 §5.2.2 and §5.2.3. Emphasis *x*,
   underline [x]{.underline}, strike ~~x~~, poetry "| line", flush [x]{.flush}, scene
   break "*** {#s-<uuid>}", placeholder []{#p-<uuid>}, anchor []{#a-<uuid>}. Paragraphs are
   separated by a blank line; a single final newline is preserved.
3. Canonical-or-unknown parsing: a construct is typed only when its bytes are its canonical
   form; everything else is an unknown node holding raw bytes, so parse then serialise is
   the identity on every UTF-8 source and unchanged files are never rewritten. Unknown
   nodes cannot be split or altered by edits.
4. Offsets: Unicode scalar positions over visible text; one U+FFFC per atomic node
   (scene break, anchor, placeholder, unknown block); markup and chapter titles excluded;
   one virtual newline between chapters (SP-spec M4 §5.2.4).
5. Identifiers: chapter UUIDs in book.toml; scene, anchor and placeholder UUIDs in the
   text; note and Darling UUIDs in their index sidecars. Files inside a book are named only
   from a typed kind plus UUIDs (layout in SP-spec M4 §5.2.1). Note bodies are named by note
   UUID, a deliberate difference from SPECIFICATION §14.1.
6. Journal: one intent shape, an operation tag plus ordered file writes (before, after),
   manifest last, used by every multi-file and manifest operation.
7. Recovery conflicts keep both versions: when any destination holds neither the recorded
   old nor new bytes, recovery keeps every on-disk file, writes Stesura's intended bytes to
   conflicts/<intent-uuid>/ with a record, clears the intent and reports "kept both".
   The core never deletes a retained copy. This differs from STO-05's adjacent conflict
   chapter, which needs the reconcile UI of M5/M6; it is the data-safe minimum.
8. API breaks accepted under D-08: Library::list returns a listing with damaged entries;
   recover_pending returns a typed outcome; Error::Conflict becomes ExternalChange;
   UnsupportedText is narrowed; markdown::encode/decode and ChapterText are removed.

Alternatives considered: in-text IDs via HTML comments (rejected: hidden HTML, §14.2);
scene IDs by ordinal in a sidecar (rejected: an external insertion silently re-associates
identities, DAT-04); raw source spans on every node (rejected: heavier clones, two
equalities); per-sidecar version numbers (rejected: one number is simpler to reason about);
"recovery overwrites" or "recovery blocks" (rejected: loses words or leaves a dead end).

Consequences: hand-wrapped paragraphs, CRLF files, a bare "***" and headings load as
read-only unknown blocks until a later, explicit conversion exists. The single-chapter
GTK path refuses chapters that are not plain prose with a message. Development libraries
written before M4 become read-only damaged entries.
```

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

<!-- CANON GAP: the bible defines no state IDs for library rows (openable, recovery pending, damaged) nor for an inline recovery-outcome message; §6.8 prescribes AdwBanner for save and I/O errors, delivered by M6 (OQ-14). EC-39 to EC-42 use plain descriptions until the canon names these states. -->

**Empty states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | Empty chapter source `""` | One empty body paragraph, `LineEnding::None`, visible text `""`, serialises to `""`. `Body::new(vec![], _)` is `InvalidDocument`. |
| EC-02 | Source `"a\n"` (editor-added final newline), `"a\n\n"` and `"a\n\n\n"` | `"a\n"` is `[P("a")]` with `Newline`. `"a\n\n"` is `[P("a"), P("")]` with `None`, as in the pre-M4 codec. `"a\n\n\n"` is `[P("a"), Unknown("\n")]`. All three round-trip byte for byte. `Newline` after a final empty paragraph is `InvalidDocument`, because it would serialise like the third case. |
| EC-03 | Empty library (no book directories) | `list` returns an empty listing. The application keeps "Create your first book." |
| EC-04 | Library whose every book is damaged | `books` is empty and `damaged` lists every book. The call succeeds. The application shows the damaged rows and the create entry, not the empty-library text. |
| EC-05 | Book with no sidecar files | Loads with empty records. The `Baseline` records each sidecar as absent. An external creation of `annotations.toml` before the next mutation gives `ExternalChange`. |
| EC-06 | Sidecar present with zero records, or note and Darling indexes with no bodies | Valid. A note or Darling body file that the index does not list is not read, not in the `Baseline` and never deleted. |
| EC-07 | `save_document` or `save_manuscript` with no change | No intent is staged and no file is touched (FR-09). Chapters that are `Arc::ptr_eq` with the baseline are not serialised. |

**Content and grammar**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-08 | Chapter holding only unsupported content (heading, list, table, link, footnote, LitRPG fence, screenplay) | Loads. Each construct is an unknown block or inline. Saving with no edit writes nothing. `prose()` returns `ProtectedContent`, so the GTK editor shows its message and does not open the text for editing. |
| EC-09 | CRLF chapter file | The whole chapter is one unknown block (rule 1), preserved byte for byte and read-only. |
| EC-10 | Non-canonical spelling of a modelled construct: `_x_`, uppercase UUID in `[]{#a-…}`, `***` without an ID, `\.`, `&#32;` between words, `**x**` | Each becomes an unknown node with its exact bytes. No typed node is created from it and nothing is rewritten. |
| EC-11 | Typed text holding a reserved character (CR, NUL, U+FFFC) through `replace`, `save` or `Paragraph::new` | `UnsupportedText`, nothing changes. `\n` in `replace` splits paragraphs. A tab is kept and serialised as `&#9;`. |
| EC-12 | Insertion exactly at the boundary of an unknown inline | Allowed. The new text is a separate `Text` leaf that takes the marks of the preceding typed character, and never extends the unknown node. |
| EC-13 | Backspace after a scene break: the range covers only the separator between the scene break and the next paragraph | `ProtectedContent`, nothing changes. A range covering the U+FFFC (with or without the separator) removes the scene break. M6 maps Backspace to that range. |
| EC-14 | Edit range ending in the middle of an unknown inline, or covering it whole | `ProtectedContent` in both cases. M4 never removes unknown content through an edit (vision P6). |
| EC-15 | Edit that would leave a mark with leading or trailing space, an empty mark or two adjacent marks of the same kind | `ChapterDocument::replace` normalises the result (trims marks to their non-space content and merges adjacent equal marks) before validation, so a valid edit never fails with `InvalidDocument`. The FR-05 property test runs `replace` on random documents and checks that every result round-trips. |
| EC-16 | Duplicate in-text identifier, in one chapter or across chapters, notes and Darlings | Load: the first occurrence in reading order is typed and later ones become unknown nodes with the same bytes. The book loads and saving without edits writes nothing. Programmatic construction with a duplicate returns `DuplicateIdentifier`. |
| EC-17 | Split at an offset inside an unknown inline or on an atomic block | `ProtectedContent`, nothing written. A split at offset 0 or at the end gives an empty half, as today. |
| EC-18 | Merge where the right chapter ends with `LineEnding::Newline` | The merged body takes the right chapter's ending. The left chapter's ending is dropped because a separator replaces it. The text-conservation validator compares visible text. |
| EC-19 | Combining mark or emoji at a mark boundary, or a range that splits a grapheme | Offsets are scalars, as today. The model accepts the edit. Grapheme-aware caret movement belongs to the editor (M6). |
| EC-20 | User text such as a title, placeholder text or note body containing `..`, `/` or NUL | It never reaches a path, because paths come only from `BookFile` (FR-14). NUL or CR in placeholder text is `UnsupportedText`; titles keep the existing `InvalidTitle` rule. |

**Error states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-21 | Chapter, body or sidecar bytes that are not valid UTF-8 | `load` returns `InvalidEncoding` and nothing is modified. The book stays listed as openable, because listing reads only the manifest. Opening it shows the message for `InvalidEncoding`. |
| EC-22 | Missing chapter file named by the manifest | `load` returns `Io(NotFound)` (the existing `reports_missing_chapter_file` smoke keeps its assertion). |
| EC-23 | Manifest at version 1 (development data written before M4), or version 3 with unknown fields | Listed as damaged with `UnsupportedVersion`. The version probe runs before strict parsing, so it is never reported as `InvalidManifest`. `load` and `recover_pending` return `UnsupportedVersion` before any write. Nothing is modified (D-08). |
| EC-24 | `schema_version` missing, negative or a string | `InvalidManifest` in the listing and `InvalidBook` from `load`. |
| EC-25 | Sidecar at a newer version, malformed, with a duplicate record ID, a non-UUID ID, or symlinked | `load` returns `UnsupportedVersion` or `InvalidSidecar`. Sidecar bytes are unchanged and the error carries no path or parser text. |
| EC-26 | Book directory named by a UUID but empty, a symlink, or a regular file | Damaged with `UnreadableManifest`. A directory whose name is not a UUID (including an interrupted `create` staging `.tmp*`) is ignored. |
| EC-27 | `books/` itself missing, a symlink or unreadable | `list` returns `InvalidBook` or `Io`. This is the only listing failure. |
| EC-28 | Pending intent file that is a directory or symlink | Damaged with `UntrustedJournal` in the listing. `recover_pending` returns `CorruptJournal` and leaves it on disk (existing `reports_corrupt_journal` smoke). |
| EC-29 | Tampered intent: a write removing a `Chapter` file, a manifest write not last, a split whose halves do not conserve the text, two writes to one file | The validator for its `OperationKind` returns `CorruptJournal` and the intent is kept. This keeps the assertions of `split_recovery_rejects_conflict_and_nonconserving_intent` and `merge_recovery_rejects_nonconserving_intent_and_external_change`, retargeted from `Conflict`. |
| EC-30 | Recovery finds a destination absent although `before` was present (deleted outside Stesura) | Treated as pending, not diverged: there is no external version to keep, so writing `after` loses nothing. The book becomes openable and the outcome is `Replayed` when nothing else diverged. |
| EC-31 | Recovery with a diverged manifest while chapter writes are pending, or a diverged chapter while the manifest write is pending | No pending write is applied. The `after` of every write (applied, pending or diverged) is retained, so Stesura's whole intended state can be rebuilt. The on-disk manifest stays, and every chapter it names exists because no write removes a chapter file, so the book opens. The outcome is `KeptBoth` with the number of copies. |
| EC-32 | Failure while writing retained copies (disk full, injected fault) | `Io` is returned and the intent stays. Copies already written stay. The next run reuses identical copies (no-clobber, compare), writes the rest and the record, then clears the intent. A retained path holding different bytes returns `ExternalChange` and is never overwritten. |

**Concurrency and interruption**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-33 | `EditingSession` meets `ExternalChange` or any other write error | The session is invalidated (`requires_reopen`), even when the error was found before any write, as today. The text stays in the caller's buffer, and reconciling it is M5's job. |
| EC-34 | Two `Library` handles on the same book in one process | The per-book lock serialises mutations. A mutation through one handle makes the other's next mutation fail with `ExternalChange` through the `Baseline` (including a sidecar written by the first). |
| EC-35 | An external writer changes a file between the final `verify` and the rename | This is the existing comparison protocol, not a distributed lock. The race window of one rename stays and is documented in Rustdoc. Recovery and every mutation take the book lock. |
| EC-36 | An intent is published after the pending check (existing test) | `RecoveryRequired`, as today. |
| EC-37 | Listing while an operation is in progress in another handle or thread | The listing takes no lock. It sees the manifest before or after its atomic rename, and the book as `RecoveryPending` while the intent exists. Recovery started then waits for the book lock and returns `NothingPending` if the operation completed. |
| EC-38 | A fault at every `FaultPoint` of every operation, and a second fault during the recovery of the first | After each failure, a reopened library lists the book, recovery finishes, and the final bytes equal those of an uninterrupted run, or the result is `KeptBoth` when the test also diverges a file. Orphan `.tmp*` files from `WriteStaged` stay on disk, are never read or deleted, and do not block listing or loading (FR-16 to FR-18). |

**Application surface (current library list; canon gap above)**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-39 | Damaged entry in the library list | A focusable, non-activatable `gtk::Label` row. Its text and accessible label name the first eight characters of the directory UUID and the reason in words (English or Italian, from `DamageReason`), for example "Book 9ef45496 cannot be opened: its book.toml cannot be read. Nothing was changed." State is readable without colour (bible §8). No modal opens and no focus moves. |
| EC-40 | Recoverable entry activated | The existing in-place recovery prompt, as today. The `has_pending_save` error collapse at `ui.rs:76` is gone, because the state comes from `BookState`. |
| EC-41 | Recovery outcome `KeptBoth { retained: n }` | `library_status` shows a `tr()` pair that says the save finished, that a file changed outside Stesura was kept, and that Stesura's version was kept in n copies in the book's `conflicts` folder (singular and plural pairs). The list is refreshed and focus returns to the title entry, as for `Replayed`. |
| EC-42 | Recovery requested while a book is open | No-op, as today (`recover_selected` returns early). |

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

- [ ] `markdown/escape.rs` canonical escape — every row of the §5.2.3 table: `\ * _ [ ] <` and backtick are always escaped; `~` and `+` only next to the same character (`a~b` stays raw, `a~~b` escapes); `&` only before an ASCII letter or `#` (`AT&T` escaped, `a & b` raw); `# > - + = | :` escaped only as the first character of paragraph content; `1.` and `2)` at content start escape only the `.` or `)`; leading and trailing space become `&#32;`; a tab anywhere becomes `&#9;`. Failure path: a character the table does not list (for example `.` mid-line, `!`, `"`) is never escaped by the serialiser.
- [ ] `markdown/escape.rs` canonicality check (used by the parser) — `\.`, `&#32;` between words, `&amp;`, an escaped letter (`\a`), `&#x20;` and `&#09;` are reported non-canonical; each canonical spelling is reported canonical. Input is a fixed table of 30+ spellings so the parser and serialiser cannot drift apart (single table, AD-01).
- [ ] `markdown::parse_body` block rules — one case per rule 1 to 6 of §5.2.2 and one per rule-3 start (`#`, `>`, `-`, `+`, `*` followed by space or end, `1.`, `1)`, `---`, `___`, `***`, `* * *`, three backticks, `~~~`, four leading spaces, `<`, `[l]:`, `[^l]:`, `:::`): each gives the expected `Block` kind. Precedence: a multi-line segment that starts with `*** {#s-…}` is one unknown block (rule 1 before rule 2). Failure path: `***` without an id and `*** {#s-<UPPERCASE-uuid>}` are unknown blocks, never `SceneBreak` (EC-10).
- [ ] `markdown::parse_body` body, poetry and flush — `| verse` is `Poetry` with the inline text after `| `; a bare `|` is an empty poetry paragraph; `[text]{.flush}` spanning the whole segment is `Flush`; `[a]{.flush} tail` is a `Body` paragraph in which the `[a]{.flush}` run is not typed. Failure path: `|verse` (no space after the bar) is not `Poetry`; whatever it parses to, it round-trips byte for byte.
- [ ] `markdown::parse_body` empty and line-ending cases (EC-01, EC-02) — `""` is one empty body paragraph with `LineEnding::None`; `"a\n"` is `[P(a)]` with `Newline`; `"a\n\n"` is `[P(a), P("")]` with `None`; `"a\n\n\n"` is `[P(a), Unknown("\n")]`; each of the four serialises back to its exact source.
- [ ] `markdown::parse_body` CRLF and reserved characters (EC-09, EC-11) — a source with `\r\n` anywhere in a segment is one unknown block holding the whole segment; NUL and U+FFFC inside a segment are kept inside an unknown node; none of these produces a typed `Text` containing a reserved character; every case round-trips byte for byte.
- [ ] `markdown::parse_body` inline scanner — `*a*` is `Marked(Emphasis)`, `[a]{.underline}` is `Marked(Underline)`, `~~a~~` is `Marked(Strike)`, `[]{#p-<uuid>}` is `Placeholder`, `[]{#a-<uuid>}` is `Anchor`; nesting `*[a]{.underline}*` keeps order and depth. Failure paths: unbalanced `*a`, overlapping `*a [b* c]{.underline}`, mark with edge space `* a*`, empty `**`, `_x_`, `**x**`, `[t](u)`, `![t](u)`, `[^x]`, code span, autolink and inline HTML each become exactly one unknown inline holding the raw bytes (EC-10), and adjacent unknown runs merge into one node.
- [ ] `markdown::parse_body` identifier spelling — only lowercase hyphenated v4 UUIDs form typed ids; uppercase, braces, a missing hyphen group and a 35-character id become unknown nodes with unchanged bytes (EC-10).
- [ ] `markdown::serialise_body` — a hand-built `Body` of each node kind serialises to the exact expected string (the golden strings), separated by a blank line, with a single final newline only for `LineEnding::Newline`; serialising never panics on any `Body` the model constructors accept (checked by the generator).
- [ ] `markdown::parse_chapter` and `serialise_chapter` — the chapter title is carried in the model, contributes no byte to the serialised source, and `parse_chapter(id, title, s)` keeps `id` and `title` unchanged for any `s`.
- [ ] `testing.rs` generator — the xorshift generator with a fixed seed yields the same 1,000-value prefix on two runs (determinism); the hostile alphabet has at least 20 characters and includes `\r`, NUL, U+FFFC, a combining mark, an emoji, tab, `\`, `*`, `_`, `[`, `]`, `~`, `&`; the exhaustive enumerator yields exactly sum(n^k, k=0..4) strings for an n-character alphabet and no duplicate. Failure path: a zero seed is mapped to a non-zero state so the generator never sticks at zero.
- [ ] Property test, law 1 (FR-05, NFR-02) — for at least 10,000 generated valid `Body` values with fixed seed (every block kind, every mark, nested marks, placeholders, anchors, unknown nodes obtained by parsing hostile text): `parse_body(serialise_body(b)) == b`. Also asserts that the generator produced at least one of each node kind so the law is not vacuous.
- [ ] Property test, law 2 (FR-06, NFR-02) — for at least 10,000 generated strings from the hostile alphabet and from mutated golden files (byte-level insert, delete and swap of scalars): `serialise_body(parse_body(s)) == s` and `parse_body` never panics. Includes the exhaustive enumeration of all strings of length 0 to 4 over the 20+ hostile characters (about 200,000 cases); each also satisfies the law.
- [ ] Property test, text preservation (FR-05) — for every enumerated string of length up to 4 used as the text of a body paragraph, an emphasis, an underline, a strike and a poetry and a flush paragraph: either `Paragraph::new` refuses it with `UnsupportedText` or `InvalidDocument`, or the parse of its serialisation yields identical visible text. No case changes text silently.
- [ ] Property test, edit closure (EC-15) — for 10,000 random (document, range, replacement) triples, `ChapterDocument::replace` either returns a typed error and leaves the chapter equal to its previous value, or returns a document that satisfies the law 1 round trip and whose visible text equals the expected splice.
- [ ] Property suite budget (NFR-02) — the combined property and exhaustive tests finish in under 60 s in the CI configuration; the test records its elapsed time and asserts the bound only under the release profile, so a slow debug runner does not hide a failing law.
- [ ] `document::Paragraph::new` — success for each style; `UnsupportedText` for `\n`, `\r`, NUL and U+FFFC in a `Text`; `InvalidDocument` for an empty `Text`, adjacent `Text` siblings, an empty `Marked`, a `Marked` whose visible text starts or ends with space or tab, the same `Mark` nested in itself and two adjacent `Marked` siblings with the same `Mark`. Each error leaves no value.
- [ ] `document::Body::new` — empty block list gives `InvalidDocument`; `LineEnding::Newline` after a final empty body paragraph gives `InvalidDocument` (EC-02); a repeated `SceneId`, `AnchorId` or `PlaceholderId` gives `DuplicateIdentifier`; the same Uuid value used as a `SceneId` and as an `AnchorId` is accepted (identifier types are separate, only same-type repeats count) — pins the documented rule.
- [ ] `document` identifiers — `new()` yields 1,000 distinct values; `from_uuid(x).uuid() == x`; `Copy`, `Ord` and `Hash` are usable in a `BTreeSet` and `HashSet`; two element kinds created in one book never share a UUID (FR-04).
- [ ] `Body::is_plain_prose` — true only for body paragraphs of unmarked `Text`; false for a mark, poetry, flush, scene break, placeholder, anchor and every unknown node.
- [ ] `document::Unknown*` construction — there is no public constructor; the only way to obtain an unknown node is `parse_body`, and `raw()` equals the exact source bytes (checked for 20 foreign constructs from the golden set). Failure path: a `Body` built through public constructors never contains an unknown node.
- [ ] `ChapterDocument::replace` typed-text edits — insert, delete and replace inside one paragraph; a `\n` splits the paragraph and the new paragraph keeps its style; inserted text takes the marks of the preceding typed character (none at paragraph start); the return value is the caret offset after the insertion. Failure paths: reversed range or range past the end gives `InvalidLocation`; replacement holding `\r`, NUL or U+FFFC gives `UnsupportedText`; a tab replacement is stored and serialised as `&#9;` (EC-11). In every error case the chapter equals its value before the call.
- [ ] `ChapterDocument::replace` protected nodes (FR-08, EC-12 to EC-14) — insertion exactly at the start or end of an unknown inline succeeds and creates a separate `Text` leaf that does not extend the unknown node; a range that starts or ends inside an unknown inline, or covers it whole, gives `ProtectedContent`; a range that covers only the separator after a scene break (EC-13) gives `ProtectedContent`; a range covering the U+FFFC of a scene break, anchor or placeholder whole (with or without a neighbouring separator) removes exactly that node. An anchor is one scalar, so the 'half an anchor' case is a range that ends inside an adjacent unknown inline while covering the anchor: it gives `ProtectedContent`. After every refusal the chapter equals its value before the call (`PartialEq` on the chapter).
- [ ] `ChapterDocument::replace` normalisation (EC-15) — deleting the interior of an emphasis down to spaces trims it, deleting its whole text removes the empty mark, and an edit that makes two adjacent same-kind marks merges them; each result passes `Body::new` validation and round-trips.
- [ ] `ChapterDocument::replace` Unicode (EC-19) — ranges counted in scalars over combining marks, emoji with ZWJ and astral characters; a range that splits a grapheme is accepted and the visible text equals the scalar-wise splice.
- [ ] `document::OffsetIndex` — `len` equals the scalar count of `visible_text`; `locate(0)` and `locate(len)` succeed; for every offset 0..=len of a fixture with emphasis, an anchor, a placeholder, a scene break, an unknown inline and an unknown block, `offset_of(locate(o)) == o`. Failure paths: `locate(len + 1)` and an `offset_of` locus naming no leaf, a block past the end, or an `inner` past the leaf each give `InvalidLocation` (FR-10).
- [ ] `Body::visible_text` (FR-10, §5.2.4) — blocks joined by one `\n`; marks contribute nothing; each placeholder, anchor, scene break and unknown block contributes exactly one U+FFFC; an unknown inline contributes its raw text; the chapter title and `LineEnding` contribute nothing; for plain prose it equals the pre-M4 decoded prose (compared with the 6 existing manuscript projection fixtures).
- [ ] `document::OffsetIndex` boundary rule — at the offset between two inline leaves, `locate` returns the earlier leaf's end (documented tie-break) and `offset_of` maps it back; at a block boundary the `\n` offset belongs to the block that precedes it. The test pins the tie-break so M5 can rely on it.
- [ ] `document::records` — `PlaceholderRecord::new` accepts text with tab and Unicode and refuses `\r` and NUL with `UnsupportedText`; `Note` and `Darling` bodies are `Body` values; `NoteTarget` covers book, chapter and anchor; a record whose id is absent from the text is accepted unchanged (§5.1.2).
- [ ] `document::BookDocument::new` — success with chapters, placeholders, notes and Darlings; `InvalidBook` for no chapter and for a repeated chapter id; `DuplicateIdentifier` for an in-text id repeated across two chapters, between a chapter and a note body, between a note body and a Darling body, a repeated `NoteId` and a repeated `DarlingId`. `set_placeholders`, `set_notes` and `set_darlings` return `DuplicateIdentifier` and leave the document unchanged.
- [ ] `BookDocument::assemble` (EC-16) — a duplicate in-text id inside one chapter, across chapters, and in a note and a Darling body: the first occurrence in reading order (chapters in manifest order, then note bodies, then Darling bodies in index order) stays typed, later ones are unknown nodes with identical bytes, the book serialises to the original bytes. Duplicate record ids inside a sidecar are `InvalidSidecar`, not demoted.
- [ ] `BookDocument::chapter_mut` — edits one chapter and leaves every other chapter `Arc::ptr_eq` with its previous value (NFR-03, NFR-04); an unknown chapter id returns `None`.
- [ ] `Manuscript::new` and `from_book` — `InvalidBook` for an empty list and a repeated chapter id, `DuplicateIdentifier` for a repeated in-text id; construction performs no parse and no re-serialisation of an unchanged chapter, asserted with a counter around `serialise_chapter` and `parse_chapter` (NFR-03: 0 re-encodes).
- [ ] `Manuscript::project` and `Projection` — chapters joined by one virtual `\n`; `position` and `offset` round-trip for every offset of a two-chapter fixture with an anchor and emphasis; the six existing projection tests keep their expectations for plain prose.
- [ ] `Manuscript::replace` — cross-chapter policy unchanged (first chapter receives the text, middle chapters emptied, last cut); an edit that removes the virtual newline gives `InvalidLocation` or the existing boundary error and changes nothing (FR-10); an edit crossing a middle chapter that holds an unknown block gives `ProtectedContent` and the manuscript equals its previous value (FR-08); `Arc::make_mut` copies only the chapters it changes.
- [ ] `Manuscript::changed_chapters` — returns exactly the chapters not `Arc::ptr_eq` with the baseline; `InvalidStructuralEdit` when chapter ids or order differ.
- [ ] Memory model (NFR-04) — a size accounting helper over the 150,000-word, 100-chapter synthetic fixture reports that one `Manuscript` clone costs at most 1.5 times the bytes of the pre-M4 `String` representation (recorded in `DEVELOPMENT.md`); after an edit to one chapter, the clone shares 99 of 100 `Arc`s.
- [ ] Performance (NFR-03) — parse plus serialise of the 150,000-word, 100-chapter fixture finishes in at most 500 ms on the release profile; in a debug run the test still executes and records the time but asserts only the round-trip result, so it is never an ignored test.
- [ ] `error.rs` (NFR-08) — for every new or changed variant (`ExternalChange`, `ProtectedContent`, `InvalidDocument`, `DuplicateIdentifier`, `InvalidEncoding`, `UnsupportedVersion`, `InvalidSidecar`) the `Display` text contains no `/`, no `\` and no `.toml`, and the variant is fieldless (a `match` without wildcard in the test fails to compile if a variant is added or gains a field); `Error` is not `#[non_exhaustive]`.
- [ ] `storage/manifest.rs` version probe (FR-11, EC-23, EC-24) — `schema_version = 1`, `3` and `2`: 1 and 3 give `UnsupportedVersion` even when the file also holds unknown fields; 2 with unknown fields gives `InvalidBook`; a missing, negative, string or float `schema_version` gives `InvalidBook` from load and `InvalidManifest` from listing; the probe runs before strict parsing.
- [ ] `storage/manifest.rs` `Manifest::validate` — the one validator used by load and by the journal: duplicate chapter ids, a file name not derived from its id, an empty chapter list and an unknown `format` or `kind` string are refused; `BookFormat` and `ChapterKind` accept only `novel` and `chapter`. A test calls it from both paths with the same invalid manifest and expects the same variant.
- [ ] `storage/book_file.rs` `BookFile::relative_path` (FR-14, EC-20) — each variant maps to its exact §5.2.1 path; for 1,000 random UUIDs every path has only fixed literals plus the hyphenated lowercase UUID, no `..`, no absolute prefix and no NUL; the type has no constructor from a string, asserted by a table over every variant (exhaustive `match`).
- [ ] `storage/book_file.rs` read mapping (§5.1.6) — one case per table cell on a temp library: absent, symlink, directory, non-UTF-8 and wrong version for manifest-in-load, manifest-in-list, chapter and sidecar columns, each giving the listed variant; the error text carries no path or parser text.
- [ ] `storage/baseline.rs` — `verify` passes for unchanged files and an unchanged absent sidecar; returns `ExternalChange` for a changed chapter, a changed manifest, a changed sidecar, a sidecar created after load (baseline recorded absence, EC-05) and a sidecar deleted after load; `verify` is read-only (directory snapshot unchanged).
- [ ] `storage/sidecar.rs` (FR-03, FR-11) — each schema (`annotations.toml`, `notes/index.toml`, `darlings/index.toml`) round-trips to records; the version probe runs first (version 3 with unknown fields gives `UnsupportedVersion`); `InvalidSidecar` for a malformed UUID, a duplicate record id, a bad `target.kind`, a symlinked file and a zero-byte file; a note or Darling body file not listed by the index is never read (EC-06); zero records are valid.
- [ ] `storage/listing.rs` classification (FR-24 to FR-26) — one case per `DamageReason`: missing `book.toml` and `book.toml` as directory, as symlink or non-UTF-8 give `UnreadableManifest`; bad TOML, a missing field or a failing `validate` at version 2 give `InvalidManifest`; version 1 and version 3 give `UnsupportedVersion`; an intent that is a directory or symlink gives `UntrustedJournal`; a healthy book with a regular intent is `BookState::RecoveryPending`; otherwise `Openable`.
- [ ] `storage/listing.rs` directory filter and order (EC-04, EC-26, EC-27) — a directory not named by a UUID (including `.tmp*`) is ignored and not reported; a UUID-named empty directory, symlink and regular file are damaged `UnreadableManifest`; `books` sorted by lowercase title then id, `damaged` by id; an empty library gives empty vectors (EC-03); `books/` missing, symlinked or unreadable returns `InvalidBook` or `Io` (the only listing failures); listing does not create `.write-lock` and does not modify any file (snapshot compare).
- [ ] `storage/journal/record.rs` (FR-13) — intent TOML at version 2 round-trips; stage is no-clobber (a second stage over an existing intent fails and the first is intact); `clear` removes it and syncs. Structural validation rules each refused with `CorruptJournal`: two writes to one `BookFile`, `before == after`, a manifest write not last, an after manifest failing `Manifest::validate`, a write removing a `Chapter` file (EC-29); an intent with `schema_version` other than 2 gives `UnsupportedVersion`.
- [ ] `storage/journal/replay.rs` classification (AD-06) — for one write, disk equal to `after` is applied, equal to `before` is pending, anything else diverged, and an absent file with `before` present is pending (EC-30); classification performs no write; the no-divergence path applies pending writes in order and is idempotent: replaying 3 times yields identical bytes (FR-13).
- [ ] `storage/journal/replay.rs` divergence (FR-21, EC-31) — when any write is diverged, no pending write is applied and the file bytes on disk are unchanged; the `after` of every write is passed to `retained`. A destination that is not a regular file gives `InvalidBook`.
- [ ] `storage/journal/retained.rs` (FR-21, FR-23, EC-32) — `conflicts/<intent>/<path>` mirrors the `BookFile` path; the copy is written no-clobber; an identical existing copy is reused; a different existing copy gives `ExternalChange` and is not modified; `record.toml` is written after all copies; `retained_copies` orders by intent id then write order, skips a directory without `record.toml`, and gives `InvalidSidecar` for a malformed record and `UnsupportedVersion` for version 3; `read_retained` returns the exact bytes, `InvalidLocation` for an unknown copy and `InvalidEncoding` for non-UTF-8 bytes; a `conflicts` directory that is a symlink is refused. Public API check: no function of the crate deletes, moves or rewrites a retained copy (a source scan test over `storage/` fails on `remove_file` or `rename` aimed at a retained path).
- [ ] `storage/journal/fault.rs` (FR-16) — `fail_at(k)` makes exactly the k-th `reach` return `Err`; `points()` equals the number of `reach` calls of the last run; with no plan armed `reach` always returns `Ok`; arming is thread-local, so a test on another thread is unaffected; the plan resets after the failing run. Build check: `cargo build --release` has no symbol `fail_at` and the module is private (FR-16 release-absence row), checked by `cargo doc --no-deps` listing no item from `fault` and by a `#[cfg(not(test))]` compile of an empty `reach`.
- [ ] `storage/journal/text_save.rs` and `append.rs` builders and validators — text save writes only changed chapters (byte-equal chapters produce no `FileWrite`, FR-09); `OperationKind::Document` includes changed sidecars and no unchanged one; append writes the new chapter then the manifest last; a validator rejects a tampered intent (changed `after` text for the wrong chapter id) with `CorruptJournal`.
- [ ] `storage/journal/merge_change.rs` split and merge builders and validators (EC-17, EC-18, EC-29) — split at 0 and at the end gives an empty half; split inside an unknown inline or on an atomic block gives `ProtectedContent` and builds no intent; merge takes the right chapter's `LineEnding`; the validator compares visible text and refuses a non-conserving intent with `CorruptJournal` (retargets `split_recovery_rejects_conflict_and_nonconserving_intent` and `merge_recovery_rejects_nonconserving_intent_and_external_change`).
- [ ] `storage/journal/deletion.rs` delete and restore builders and validators — delete writes the archive `.deleted-<uuid>.toml` at version 2 and then the manifest, removes no chapter file, and restore recreates the manifest entry at the archived index; the validator refuses an archive whose chapter text differs from the intent with `CorruptJournal`; an archive at another version gives `UnsupportedVersion`.
- [ ] `storage/metadata_change.rs` — rename and reorder are `OperationKind::Metadata` intents with one manifest write; an invalid title gives `InvalidTitle` and builds no intent.
- [ ] `storage` error mapping for content (OQ-08) — a journal holding text the old codec rejected (heading, emphasis, CRLF) is not `CorruptJournal`: validation and replay accept it, because an intent holds bytes (rewrites the journal decode-failure test).
- [ ] `ui/library_text.rs` (FR-27, OQ-10) — an exhaustive `match` over `DamageReason` (4 variants) and `RecoveryOutcome` (3 variants, with singular and plural for `KeptBoth`) returns a non-empty English and Italian string for each; no string contains a path, `/` or `.toml`; the Italian string differs from the English one; the damaged text names the first eight characters of the directory UUID.
- [ ] `ui/error_text.rs` — every new or renamed `Error` variant (`ExternalChange`, `ProtectedContent`, `InvalidDocument`, `DuplicateIdentifier`, `InvalidEncoding`, `UnsupportedVersion`, `InvalidSidecar`) has an English and an Italian message that names the cause and the safe state; the build fails if a variant is missing (no wildcard arm).

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

- [ ] `Library::load` golden books (FR-07, FR-09, EC-08) — for each golden book under `tests/golden/` (one per modelled element, one per preserved foreign syntax: heading, list, table, link, image, footnote, LitRPG fence, screenplay, CRLF, hand-wrapped paragraph, uppercase-UUID anchor): `load` succeeds, `prose()` returns `ProtectedContent` where the chapter is not plain prose, and `save_manuscript` with no edit stages no intent (EC-07) and leaves every file's bytes and modification state identical (hash of every file before and after).
- [ ] `Library::load` mixed book (FR-07) — three chapters where only the second holds a heading and a table: the book loads, the other two chapters are typed, and no whole-book error occurs; this replaces the removed whole-book rejection tests.
- [ ] `Library::load` errors (EC-21, EC-22, EC-23, EC-25) — non-UTF-8 chapter, body and sidecar give `InvalidEncoding`; a missing chapter file gives `Io(NotFound)`; a version 1 or 3 manifest and a version 3 sidecar give `UnsupportedVersion`; a malformed, symlinked or duplicate-id sidecar gives `InvalidSidecar`. In every case the directory snapshot is identical afterwards and the error text has no path.
- [ ] `Library::load` pending intent (EC-36) — a book with a pending intent returns `RecoveryRequired` and nothing is modified; an intent staged after the pending check but before the lock is taken gives `RecoveryRequired` (existing test kept).
- [ ] `Library::save_manuscript` and `save_document` (FR-04, FR-09, FR-19) — an edit confined to chapter 2 changes only that chapter file (hash compare) and refreshes the baseline; a changed sidecar is written in the same intent; ids of all identified elements are identical after reload; `InvalidStructuralEdit` when chapter ids or order differ; `DuplicateIdentifier` for a duplicate in `next`; after a failed save the baseline and document are not updated (they change only after the intent is cleared).
- [ ] External change detection (FR-19, FR-20, EC-05, EC-34) — external edit of a chapter, of the manifest, of a sidecar read at open, creation of an absent sidecar, and deletion of a sidecar and of a chapter after open: each following `save`, `save_manuscript`, `append_chapter`, `split_chapter`, `merge_chapters`, `delete_chapter`, `restore_deleted_chapter`, `set_chapter_title` and `move_chapter` returns `ExternalChange` (never `Conflict`, which no longer exists), writes no intent and modifies no file. Two `Library` handles: a mutation through handle A makes handle B's next mutation fail with `ExternalChange`, including after A wrote a sidecar.
- [ ] Error-type separation (FR-20, FR-22) — a compile-time check that `RecoveryOutcome` and `Error::ExternalChange` are distinct types, and a runtime check that no recovery path returns `ExternalChange` for a diverged destination (only for a retained path that holds different bytes, EC-32).
- [ ] `Library::save` single-chapter path (FR-28, FR-09, AD-10) — one-chapter plain-prose book: saving equal prose writes nothing; changed prose writes only that file atomically; a chapter holding emphasis, a heading or a scene break gives `ProtectedContent` from `prose()` and from `save`; a two-chapter book gives `MultiChapterUnsupported` with the pre-M4 message; prose containing U+FFFC, CR or NUL gives `UnsupportedText`.
- [ ] `Library::list` rewrite of the old failing-list tests (FR-24, FR-25; replaces `storage.rs` tests near lines 590 and 627) — library of three books where the second has an unreadable manifest: `Ok` listing with two healthy entries and one `DamagedBook { id, reason: UnreadableManifest }`, the healthy books still `load`; every book damaged gives only `damaged`; invalid manifest and version 2-vs-1 books give `InvalidManifest` and `UnsupportedVersion`; the call never returns `Err` for per-book damage and never modifies a file or takes a lock.
- [ ] `Library::list` and recovery state (FR-26, EC-37) — a book with a pending intent is `RecoveryPending`, not damaged; `load` is refused with `RecoveryRequired`; after `recover_pending` the next listing shows `Openable`. A thread holds the book lock during a mutation while another lists: the listing returns without waiting and shows the manifest from before or after the atomic rename.
- [ ] `Library::recover_pending` outcomes (FR-22, EC-30) — three books: no intent gives `NothingPending`; a replayable intent gives `Replayed` and the final bytes equal an uninterrupted run; a conflicting intent gives `KeptBoth { retained: 1 }` for one diverged write and `retained` equal to the number of writes for a multi-write intent. Failure paths: a manifest at another version gives `UnsupportedVersion` and the intent is kept; an intent that is a directory or symlink gives `CorruptJournal` and stays on disk (EC-28); a destination that is a directory gives `InvalidBook`.
- [ ] Recovery keeps both versions (FR-21, FR-23, EC-31) — for each of text save, split, merge, delete, restore and metadata: stage and publish part of the writes with fault injection, change one destination externally (chapter case and manifest case), run recovery: the external bytes are byte-identical to before recovery, `conflicts/<intent>/` holds the `after` bytes of every write plus `record.toml` with the right reasons (`diverged`, `not-applied`, `applied`), the intent is gone, the book lists as `Openable` and `load` succeeds with every chapter file named by the manifest present. Words from the intended version are found in `read_retained`.
- [ ] Retained copy persistence (FR-23) — a book with two retained copies from different intents: `retained_copies` lists both, ordered; then `save_manuscript`, `split_chapter`, `merge_chapters`, `delete_chapter`, `restore_deleted_chapter`, `append_chapter` and a second `recover_pending` run; both copies and their bytes are unchanged and still listed. A directory snapshot test asserts no operation touches `conflicts/`.
- [ ] Recovery failure while retaining (FR-21, EC-32) — fault at `RetainedWritten(j)` for each j and at `RetainedRecorded`: `Io` is returned, the intent stays, no file is lost, copies already written remain; a second `recover_pending` reuses identical copies, writes the rest and the record, clears the intent and returns `KeptBoth`. A pre-existing retained path holding different bytes gives `ExternalChange` and the bytes are not overwritten.
- [ ] Fault-injection matrix (FR-16, FR-17, NFR-01, EC-38) — for each `OperationKind` (text, document, append, split, merge, delete, restore, metadata) and each k from 1 to the number of points, run the operation with `fail_at(k)`: (a) the operation fails exactly at step k and `points()` equals the declared count (`1 + 2n + 2 + 1` with a manifest write, `1 + 2n + 1` without); (b) after reopening, the library lists the book (`Openable` or `RecoveryPending`, never damaged), `recover_pending` returns `Replayed` or `NothingPending`, `load` succeeds, and the final bytes equal those of an uninterrupted run; (c) every word flushed before the failure is present (word-set comparison over a Unicode synthetic fixture). The matrix runs twice per operation: once plain, and once with an external divergence injected after the failure so recovery also reaches `RetainedWritten(j)`, `RetainedRecorded` and the intent-clearing point of the kept-both path (OQ-20); in that run (b) expects `KeptBoth` and the retained-copy invariants of the recovery rows. The test asserts it ran 100 percent of the (operation, step) pairs by counting them against the declared counts.
- [ ] Fault during recovery (FR-17, EC-38) — for each operation, k fixed at a mid-publish step, then recovery with `fail_at(m)` for each m: `recover_pending` fails with `Io`, a third run finishes and the final state equals that of an uninterrupted recovery; repeated twice more (replay idempotency, FR-13).
- [ ] Orphan temp files (FR-18, EC-38) — after `WriteStaged` faults, `.tmp*` files remain; `list`, `load` and `recover_pending` succeed, the temp files are not read as chapter content, not listed as books or sidecars, not deleted, and their bytes are unchanged. A stray file named like the library temp pattern placed by the test is likewise ignored. Negative: a stray `.tmp*` that is a symlink or directory does not break listing or loading.
- [ ] Idempotent replay of every operation (FR-13, FR-15) — each of the eight operation kinds replayed once and then twice more from the staged-intent state gives identical bytes; a replay over a destination that already holds `after` writes nothing.
- [ ] Operations parity (FR-15) — each of the seven existing operations (text batch save, append, split, merge, delete, restore, metadata) on a synthetic book compared with golden fixtures captured from the pre-M4 implementation: files, manifest and return value equal (apart from the version 2 envelope); every pre-M4 journal and deletion test is kept or rewritten with an equal or stronger assertion, and the retargeted ones (`Conflict` to `ExternalChange`) are listed in the PR (NFR-06).
- [ ] Sidecar write path (FR-03, FR-14, EC-20) — `save_document` with a new note, a Darling and a placeholder creates `notes/`, `darlings/` and `annotations.toml` after a `symlink_metadata` check; a symlinked `notes/` or `conflicts/` is refused with `InvalidBook` and nothing is written; record text and titles containing `..`, `/`, NUL, and path-like names never create a file outside the book directory (directory tree snapshot compare).
- [ ] Concurrency (EC-34, EC-35) — two threads each running a text save on the same book through separate `Library` handles: the per-book lock serialises them, exactly one succeeds and the other returns `ExternalChange`, and the book loads with one of the two texts, never a mix. Documents the one-rename race window rather than asserting it away.
- [ ] `EditingSession` compatibility (FR-28, EC-33) — the existing 29 `editing_session.rs` tests pass with only `Conflict` retargeted to `ExternalChange`; `ProtectedContent` from a stored unknown block invalidates the session only when raised by a write; `ExternalChange` found before any write still sets `requires_reopen`; the public signatures compile unchanged (callers need no source change).
- [ ] Application `--smoke` (FR-27, EC-39 to EC-42) — `xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke` on a synthetic library with one healthy, one damaged (unreadable manifest) and one recoverable book: the damaged row is a focusable, non-activatable label with accessible text naming the eight-character id and the reason, and no modal opens; the recoverable row activates the existing prompt, and its state comes from `BookState` rather than from a collapsed `has_pending_save` error (EC-40); a replayed and a kept-both recovery each update `library_status` with the right English or Italian pair, refresh the list and return focus to the title entry; recovery while a book is open is a no-op; the library with only damaged books shows rows and the create entry. `failure_smoke.rs` and `projected_group_smoke.rs` match `RecoveryOutcome` exhaustively and do not read a bool.
- [ ] Application single-chapter refusal (FR-28, AD-10, EC-08) — opening a book whose one chapter is not plain prose shows the `ProtectedContent` message and does not open the text for editing; a book with more than one chapter shows the pre-M4 message.
- [ ] Gate checks, not Rust tests (NFR-05, NFR-07, NFR-09, NFR-10) — `cargo test --locked --no-default-features`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0; `Cargo.lock` unchanged (`git diff --exit-code Cargo.lock`); `cargo tree --no-default-features` lists no gtk, gio or glib package; `cargo doc --no-deps` has 0 warnings for new modules; no file in `storage/` exceeds 800 lines and no source file exceeds 500 aggregate complexity (measured with the tool in use, or disclosed as not measured); the zero-ignored-tests count is recorded. These run in the existing application workflow commands (§5 of AGENTS.md); any gate no CI step runs is reported as not run, not green.
- [ ] ADR deliverable (FR-12, MC-03) — a doc check that `DEVELOPMENT.md` contains ADR-15 with status Proposed and the eight decisions of §5.4 (grammar, identifiers, version rules, offset semantics, sidecar layout, conflict-copy location, API changes to `list` and `recover_pending`, journal shape), and that the number follows the last ADR in `docs/SPECIFICATION.md`; the milestone report states MC-03 as not met and M5 as blocked until the owner records approval.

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

<!-- CANON GAP: ${docs-root}/canon/ui-design-bible.md exists, but §6.8 requires an AdwBanner for save and I/O errors and §6.4 a "Kept as in the file" block; both are delivered by M5/M6. M4 asserts that the current library surface is kept and that bible §8 accessibility holds, not banner compliance. -->

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | A synthetic chapter source with a title, two paragraphs, a scene break, a poetry paragraph and a flush paragraph | it is parsed | the model holds one node of each block kind in source order with the expected text |  |
| FR-01 | A source with a line that matches no block kind | it is parsed | that line becomes an unknown node and the other blocks are typed (no block is dropped) |  |
| FR-02 | A paragraph containing emphasis, underline, strike, a placeholder and an anchor | it is parsed | each inline node is typed, nested and ordered as in the source, and the visible text excludes the markup |  |
| FR-02 | Unbalanced or overlapping inline markers | the paragraph is parsed | the unmatched span is kept as raw text of an unknown inline node and no typed node is created from it |  |
| FR-03 | A book with one note and one Darling | the sidecars are written and the book is reloaded | both records come back equal, each with its original UUID, from versioned sidecar files |  |
| FR-03 | A sidecar whose record has a malformed UUID | the book is loaded | loading is refused with a typed invalid-sidecar error and the sidecar bytes are unchanged |  |
| FR-04 | A model with every identified element | it is edited in unrelated places, saved and reloaded | every UUID is identical before and after |  |
| FR-04 | Two elements created in the same book | their identifiers are compared | all UUIDs are distinct and a duplicate UUID in a source is refused with a typed error |  |
| FR-05 | For each modelled element, a model built from the seeded generator (at least 10,000 cases, fixed seed) | it is serialised and parsed | the parsed model equals the original, with zero failures |  |
| FR-05 | The exhaustive enumeration of every string up to length 4 over at least 20 hostile characters (markup characters, \r, NUL, combining marks, emoji) | each is used as text of every element kind, serialised and parsed | text is preserved exactly or the construction is refused with a typed error; no case alters text silently |  |
| FR-06 | Any golden file and any source from the seeded generator, including invalid markup and alternate escape spellings | it is parsed and serialised | the output equals the input byte for byte | `markdown.rs` `unsupported_source_is_rejected` is rewritten to assert preservation, not deleted |
| FR-06 | Source containing \r\n, NUL, a lone backslash at the end, and bytes that are not valid UTF-8 | each is parsed | valid UTF-8 round-trips byte for byte; invalid UTF-8 is refused with a typed invalid-encoding error and nothing is modified |  |
| FR-07 | Golden chapters containing a heading, a list, a table, a link, an image, footnote syntax, LitRPG syntax and screenplay syntax | the book is loaded and saved without edits | every construct sits in an unknown node, the book loads, and the saved bytes equal the original (vision NG4, P6; parent OQ-19) | `Library::load` rejection tests are rewritten |
| FR-07 | A book of three chapters in which only the second holds unsupported content | the book is loaded | all three chapters load and are listed; no whole-book error is reported | `journal.rs` mapping of decode failure to `CorruptJournal` is rewritten for content |
| FR-08 | A paragraph that contains an unknown node | an edit tries to insert text inside the unknown node | the edit is refused with a typed fieldless refusal error and the manuscript is equal to its state before the edit | `manuscript.rs` failed-edit test extended |
| FR-08 | A paragraph with an anchor | an edit replaces a range covering half of the anchor marker | the edit is refused with the same typed error; an edit covering the whole anchor with an explicit removal succeeds |  |
| FR-08 | A scene break followed by a paragraph | an edit covers only the separator between them | the edit is refused with the typed protected-content error and the manuscript is unchanged; an edit covering the scene-break marker whole removes exactly that node (EC-13) |  |
| FR-09 | A golden book directory | it is opened and saved with no edit | no chapter, sidecar or manifest file is rewritten and every file hash is unchanged |  |
| FR-09 | The same book with an edit confined to chapter 2 | it is saved | only chapter 2 changes on disk; every other file hash is unchanged |  |
| FR-10 | Text with emphasis, an anchor and a note marker, and a two-chapter manuscript | offsets are resolved | offsets count Unicode scalar values of visible text only, the chapter boundary counts one virtual newline, and each offset maps to one node and inner position | `manuscript.rs` projection tests keep passing for plain prose |
| FR-10 | An offset beyond the end of a chapter, or one that falls on the virtual newline for an edit that would remove it | it is resolved or edited | a typed out-of-range or boundary error is returned and nothing changes |  |
| FR-10 | A chapter with an unknown inline, an unknown block and a scene break | its visible text and offsets are computed | the unknown inline contributes its raw characters, each atomic node and unknown block contributes one U+FFFC, and `locate` and `offset_of` round-trip for every offset (§5.2.4) |  |
| FR-11 | A book written by the current code | it is loaded and saved | the manifest and each sidecar carry the current format version and the unmodified bytes are not rewritten |  |
| FR-11 | A manifest or sidecar with a higher version number than the code supports | the book is opened or mutated | a typed unsupported-version error is returned and no file in the book is modified | `storage.rs` schema_version = 1 compatibility test (near line 684) is removed deliberately under D-08 |
| FR-12 | The M4 branch | `DEVELOPMENT.md` is read | an ADR exists with status Proposed that states the grammar, identifier scheme, version rules, offset semantics, sidecar layout, conflict-copy location and the API changes to `list` and `recover_pending` |  |
| FR-12 | The ADR before owner approval | a review checks the milestone gate | MC-03 is reported as not met and M5 is reported as blocked until the owner records approval (parent OQ-19) |  |
| FR-13 | An operation that writes two chapters, one sidecar and the manifest | its intent is replayed once, then twice more | the final bytes are identical after each replay |  |
| FR-13 | An intent whose destination holds neither the before nor the after bytes | it is replayed | replay does not overwrite the destination and reports a divergence that FR-21 resolves | journal `Conflict` assertions updated to the new contract |
| FR-14 | A sidecar kind and a book UUID | the sidecar path is built | the path is inside that book directory and has no component taken from user text |  |
| FR-14 | A user-supplied title or name containing `..`, `/` or NUL | it is used as record content | it never reaches a path, and no file is created outside the book directory |  |
| FR-15 | Each of the seven existing operations on a synthetic book | it is run through the generalised journal | results (files, manifest, outcome) equal those of the previous implementation recorded in golden fixtures | existing journal, deletion and merge tests keep their assertions except documented `Conflict` ones |
| FR-15 | An operation interrupted after staging, before any write | recovery runs | the operation either completes or leaves the old state as before M4, with no partial chapter text |  |
| FR-16 | The fault-injection hook set to step k, for each k from staging to clearing | an operation runs | it fails exactly at step k and the number of reachable steps equals the number declared by the operation |  |
| FR-16 | The hook compiled in a release build | the build is inspected | the hook is absent from release and from the public non-test API |  |
| FR-17 | Every operation type and every step k | a failure is injected at k, the library is reopened and recovery runs | the book loads and every flushed word is present, for 100 % of operation and step pairs |  |
| FR-17 | A failure injected during recovery itself | recovery is run again | it finishes and the final state equals that of an uninterrupted recovery |  |
| FR-18 | A book directory with a stray temp file named like the library temp pattern | the library is listed and the book loaded | the temp file is neither read as content nor deleted, and the book loads |  |
| FR-19 | A book with a sidecar read at open time | the sidecar bytes change on disk and a mutation is attempted | the mutation is refused before any write with the external-change error |  |
| FR-19 | A book whose sidecars are unchanged | a mutation is attempted | it succeeds and the baseline is refreshed |  |
| FR-20 | A book edited externally after it was opened | a text save is attempted | a typed external-change error is returned, no file is modified, and the error differs from every recovery outcome | `Error::Conflict` assertions in storage tests are retargeted to the new variant |
| FR-20 | A book not edited externally | a text save is attempted | the save succeeds and nothing is reported as a conflict |  |
| FR-21 | A pending intent whose destination file was changed externally after the crash | recovery runs | the on-disk file is byte-identical to before recovery, a retained copy of the intended bytes exists inside the book, the intent is gone and the book opens |  |
| FR-21 | The same case with retained-copy storage failing | recovery runs | the intent is kept, no file is lost, a typed storage error is returned, and a second run succeeds |  |
| FR-21 | A pending multi-write intent (text save of two chapters and the manifest) interrupted after the first write, with the manifest changed externally | recovery runs | no pending write is applied, the retained copies hold the intended bytes of all writes, the on-disk manifest is unchanged, every chapter it names exists, and the book loads (EC-31) |  |
| FR-22 | A book with no pending intent, one replayable intent and one conflicting intent | recovery runs on each | the outcomes are nothing pending, replayed and kept both with a retained count of 1, respectively |  |
| FR-22 | Source search of the application for the old `bool` result | the code is built | no caller reads recovery as a bool and the build is exhaustive over the outcome variants | `ui.rs`, `failure_smoke.rs` and `projected_group_smoke.rs` updated |
| FR-23 | A book with two retained copies | it is listed through the core API, then saved, split, merged and recovered again | both copies are enumerated and their bytes are unchanged after every operation |  |
| FR-23 | An attempt to delete or overwrite a retained copy through any core operation | it is run | the operation is refused or has no such path, and the copy remains |  |
| FR-24 | A library of three books where the second has an unreadable manifest | it is listed | two healthy entries and one damaged entry are returned, and the call succeeds | `storage.rs` tests near lines 590 and 627 that assert listing fails are rewritten deliberately |
| FR-24 | A library whose every book is damaged, and an empty library | each is listed | the first returns only damaged entries; the second returns an empty listing; neither fails |  |
| FR-25 | Books with an unreadable manifest, an invalid manifest and a higher version | they are listed | each damaged entry has its directory identifier and the matching distinct reason, with no path or parser text in the value |  |
| FR-25 | A book directory whose name is not a UUID | it is listed | it is ignored or reported with a typed reason; no panic and no path in the error |  |
| FR-26 | A book with a pending intent and a healthy manifest | the library is listed | the entry is recoverable and not damaged, and recovery started from it ends with a typed outcome |  |
| FR-26 | A recoverable book | an open is attempted before recovery | the open is refused with the existing pending-recovery error and nothing is modified | existing pending-blocks-load tests unchanged |
| FR-26 | A synthetic library with a recoverable book, run in the `--smoke` binary | the row is reached by keyboard | the row has an accessible name that states the book and that recovery is needed, in text and not by colour only (bible §8); activating it starts recovery in place without a modal dialog |  |
| FR-27 | A synthetic library with a damaged and a recoverable book, run in the `--smoke` binary | the library screen is built | the damaged row is non-openable and the recoverable row offers recovery, each with an English and an Italian message for its typed variant; healthy books stay openable. Canon: rows use the existing library list surface; the bible §6.8 save and I/O error pattern is `AdwBanner` (canon gap, see §7.3 notice) | `failure_smoke.rs`, library smoke |
| FR-27 | The same screen under keyboard-only use and a damaged entry | it is navigated | the damaged row is reachable and announced with its name and state in text, readable without colour (bible §8), no modal dialog opens and focus stays where the author was (NAT-01) |  |
| FR-27 | A recoverable book whose intent diverged | recovery is started from its row | `library_status` shows the English or Italian kept-both message with the retained count (singular and plural forms), the list is refreshed and focus returns to the title entry, as for a replayed recovery (EC-41). Canon: no named state exists for this message (canon gap, see §7.3 notice and OQ-14); bible §8 accessibility applies |  |
| FR-28 | A one-chapter synthetic book | it is edited through `prose()` and `Library::save`, and through `EditingSession` | behaviour and public signatures match the pre-M4 tests, with no compile change in `editing_session.rs` callers | existing `editing_session.rs` 29 tests keep passing |
| FR-28 | A book of more than one chapter opened through the single-chapter path | the application opens it | the pre-M4 refusal message is unchanged (M6 owns the change) |  |

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

- [ ] **OQ-01** — [ASSUMED] Preservation strategy: the parser keeps raw source spans on every node and unknown content is a typed node with its raw bytes, so unchanged nodes re-emit identical bytes; only edited nodes are canonicalised. Alternative (rejecting on load) is excluded because it conflicts with FR-07 and FR-10.
- [ ] **OQ-02** — [ASSUMED] Offset space: the editor-facing offsets count visible text only (markup excluded), with the node mapping as a side table; source offsets are internal. This is the recommended resolution of assessment Critical 3 and must be frozen before M5.
- [ ] **OQ-03** — [ASSUMED] Sidecar layout: one versioned sidecar file per kind per book (notes, Darlings, and identifier records for scenes, anchors and placeholders as needed) inside the book directory, with only the identifier of an anchor or placeholder embedded in the chapter text. The exact file names and the Markdown syntax of scene, poetry, flush, underline and strike are chosen by sp-architect and fixed in the ADR (FR-12).
- [ ] **OQ-04** — [ASSUMED] Property testing uses a seeded in-tree generator plus exhaustive short-string enumeration, with no new crate (NFR-07). Adding a property-test crate would need vendoring and owner approval.
- [ ] **OQ-05** — [ASSUMED] Manifest versioning: `schema_version` is bumped once, the version-1 compatibility test is dropped (D-08), and no migration is written. Unknown fields at the supported version stay an error (`deny_unknown_fields`); only a higher version is refused as unsupported. Preserving unknown future fields is not required.
- [ ] **OQ-06** — [ASSUMED] Kept-both location: the retained copy is stored inside the book directory in a reserved conflicts area, named by the intent identifier, and is exposed through the core API. The exact layout belongs in the ADR.
- [ ] **OQ-07** — [ASSUMED] `Library::list` changes to a listing type holding healthy books and typed damaged entries, and `recover_pending` returns a typed outcome. Both are breaking API changes, accepted under D-08 and documented in the ADR and the PR.
- [ ] **OQ-08** — [ASSUMED] Error split: `UnsupportedText` separates edit refusal from invalid encoding, and `Conflict` separates external change from recovery divergence (recovery divergence is no longer an error). Journal decode failure of content no longer maps to `CorruptJournal`.
- [ ] **OQ-09** — [ASSUMED] Footnote, LitRPG and screenplay syntax are preserved as unknown nodes in M4 and become typed when their modules arrive (parent OQ-19, MOD-05).
- [ ] **OQ-10** — [ASSUMED] Application messages for FR-27 are inline English/Italian `tr()` pairs, because the Gettext catalogs are delivered by M2 in parallel; converting them is part of integrating M2.
- [ ] **OQ-11** — [ASSUMED] Per-edit performance: full-chapter reparse is acceptable in M4; incremental parsing and a rope or chunk index are deferred to M5. [OUT-OF-SCOPE-FOR-THIS-MILESTONE]
- [ ] **OQ-12** — [ASSUMED] The existing test counts in section 1.1 were counted, not executed. The baseline run of `cargo test --locked --no-default-features` is recorded before build starts.
- [ ] **OQ-13** — Owner approval of the format ADR (parent OQ-19, MC-03) cannot be produced by the pipeline. [ASSUMED] M4 is complete when the ADR is Proposed and the other gates pass; the phase transition to M5 waits for the owner's recorded approval. Please confirm this reading at the spec gate.
- [ ] **OQ-14** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] The reconcile UI for kept-both versions, the persistent `AdwBanner` save-failure pattern (bible §6.8) and the "Kept as in the file" read-only block (bible §6.4) belong to M5 and M6. CANON GAP for M4: M4 keeps the current library surface and shows messages with it; it does not implement the banner.
- [ ] **OQ-15** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Concurrent-process locking tests, snapshots and backups, and conflict handling for sidecars written by modules not yet existing (M7 is the first sidecar consumer).
- [x] **OQ-16** — Vision check: no conflict with the vision. P2, P3, P6, D1 and NG4 are served; NG1 to NG7 are untouched. [RESOLVED] no blocking flag.
- [ ] **OQ-17** — [ASSUMED] (sp-qa) Test placement: the property and exhaustive tests live as unit tests inside `crates/stesura-core/src/` (`testing.rs`, `#[cfg(test)]`), the golden fixtures under `crates/stesura-core/tests/golden/` are read with `include_str!` or `include_bytes!` from unit tests, and no integration-test crate or new dependency is added (NFR-07, parent constraint). Confirm if an out-of-`src` Rust integration-test target is wanted instead.
- [ ] **OQ-18** — [ASSUMED] (sp-qa) NFR-02 timing and NFR-03 and NFR-04 numeric bounds are asserted only under the release profile; debug runs still execute the tests and the round-trip assertions but not the time bound, so no test is `#[ignore]`. The CI step that runs the release profile for these tests is not defined in the current command contract (AGENTS.md section 5); if none exists, the bounds are measured and recorded in `DEVELOPMENT.md` by hand and reported as not CI-verified. Testability-limiting: the 500 ms and 60 s gates need that decision.
- [ ] **OQ-19** — [ASSUMED] (sp-qa) Source-scan and compile-time checks (FR-16 release absence, FR-23 no deletion API, NFR-08 exhaustive `match`, NFR-05 file size and complexity) are expressed as unit tests that read `src/` or as command gates. Aggregate cyclomatic complexity has no tool in the repository; per AGENTS.md section 2.6 it must be disclosed as unmeasured if no tool is chosen.
- [ ] **OQ-20** — [ASSUMED] (sp-qa) Contradiction in the PM rows to resolve at implementation: FR-16 and NFR-01 require 100 percent of (operation, step) pairs, while §5.1.7 gives retained-copy points only for recovery with divergence. The matrix in §7.2 therefore runs each operation twice, once without and once with an injected external divergence, so the retained-copy points are reached too; the declared count includes them only in the second run.
- [ ] **OQ-21** — [ASSUMED] (sp-qa) Assertion for the FR-18 negative row (temp entry that is a symlink or directory): the spec says temp files are ignored; behaviour of `list` and `load` for a `.tmp*` symlink inside a book directory is not stated beyond that. The tests assume it is ignored like a regular temp file.
- [ ] **OQ-22** — [ASSUMED] (sp-qa) FR-27 UI compliance: the bible exists, but names no component or state for damaged or recoverable library rows, nor for the kept-both message (CANON GAP already filed in §4.1, §6.1 and §7.3). The acceptance rows assert feature-intrinsic behaviour plus bible §8 accessibility only. `[CANON-DEFERRED]` for the Bookshelf (§6.6), AdwBanner (§6.8) and "Kept as in the file" (§6.4) compliance checks until M5 and M6 deliver them.
- [ ] **OQ-23** — [ASSUMED] (sp-qa) Parent FR-06 in FR-10 wording says "typed out-of-range or boundary error"; the tests assume `InvalidLocation` for both an out-of-range offset and an edit removing the virtual newline, because §5.1 defines no other variant. Confirm no dedicated boundary variant is wanted.
- [ ] **OQ-24** — Testability check: no open question blocks writing the tests. OQ-13 (owner approval of the ADR) blocks only the phase transition to M5, not any test in this strategy.

---

## 9. Glossary

Inherited from the parent specification (`docs/specs/lp-20261217-stesura-1-0-spec.md` §9); no new terms.
