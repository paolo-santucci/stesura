I did not write the report file. This role is read-only and the caller persists artifacts, so the report is below, written for `/home/stesura-dev/stesura/docs/specs/sp-20261220-m4-versioned-format-lossless-roundtrip-assessment/session-consumers-review.md`. It comes from static review only: I ran no tests, and I read only the symbols named below.

# M4 session-consumers review: editing_session, error, GTK app

**Scope read:** `crates/stesura-core/src/{error,editing_session,manuscript,markdown,storage}.rs`, `storage/journal.rs` (grep only), and `src/ui.rs`, `src/ui/error_text.rs` and `src/ui/*smoke.rs`. I did not read `storage/journal/*`, the sidecar paths or the full journal state machine.

## Summary
`editing_session` and the GTK app depend on a small, stable surface. That surface is `Manifest`/`Chapter`/`Book` as public fields, `OpenedBook::{prose,chapter_prose}`, `markdown::{encode,decode}`, `Library::{list,load,save,recover_pending,has_pending_save}` and the `Error` enum. M4 changes the shape of the model and the format. It therefore forces edits in three places: the public manifest fields (used by about 40 call sites), `Library::list` (one bad book fails the whole library), and `Error` (no variant for "both versions kept" or "damaged book"). The error layer is already typed and exhaustively matched, so adding variants is cheap and compiler-guided.

## Findings

### Critical (blocks or shapes M4)

**C1. `Library::list` aborts on the first damaged book (FR-10).**
- `crates/stesura-core/src/storage.rs:97-118`.
- `books.push(self.manifest(id)?)` propagates the first `InvalidBook`, `Io` or symlink error.
- The UI (`src/ui.rs:61-95`) then shows only an error string, so one bad book hides every other book.
- Fix: change the return type to a typed listing, for example `Vec<LibraryEntry>` with `enum LibraryEntry { Book(Manifest), Damaged { id: Uuid, reason: DamageKind } }`, or `struct Listing { books, damaged }`. Do not collapse errors into `Option`.
- Keep the failing book's UUID, because the directory name is the only trustworthy identity once `book.toml` is unreadable.
- Do not put a path or parser text in `DamageKind`. The existing rule is that only `Error::Io` carries data.

**C2. The on-disk model is a public, stringly-typed struct used everywhere.**
- Evidence:
  - `storage.rs:24-47`: `Chapter.kind: String`, `Book.format: String`, `schema_version: u32`, all `pub`.
  - `Chapter.file` is validated against `chapter_file(id)` at `storage.rs:285-300`, so the file name is derived, not independent data.
- Consumers that read `book.manifest.*` directly:
  - `ui.rs:185, 543, 593-595`
  - `ui/failure_smoke.rs:63-64, 103, 120-121, 138, 169`
  - `ui/projected_group_smoke.rs:14, 15, 78, 79, 119, 120`
  - `editing_session.rs:150, 161, 195-199` and about 25 test sites
- Any model change (typed `kind`, sidecar references, a `format` enum, a version bump) breaks all of these at once.
- Fix:
  - Freeze the model first, then add accessors on `OpenedBook` (`book_id()`, `title()`, `chapter_ids()`).
  - Tests then stop poking at `manifest.chapters[0].file`.
  - The smokes need an `OpenedBook::chapter_path` (or a test-only helper) instead of building the path from `manifest.chapters[0].file` (`ui.rs:595`, `failure_smoke.rs:64, 121`).
- `Manifest` is also compared with `==` (`editing_session.rs:195-199`), so the new model must keep `PartialEq`.

**C3. There is no typed error for "both versions kept" or "damaged book" (FR-09, FR-10).**
- `error.rs:17-52`. `Error::Conflict` is one undifferentiated variant. The same `Conflict` is returned from about 20 sites in `journal.rs` (for example lines 288, 291, 295, 324, 347 and 413-609). It covers both a stale `OpenedBook` baseline and a recovery in which a destination holds neither the old nor the new text.
- The UI cannot distinguish "reload and retry" from "your text and the disk text both exist, choose".
- Fix, to be decided in the spec:
  - Split the meaning. Either keep `Conflict` for a stale baseline and add `RecoveryConflict`, or return a value such as `Recovered::Conflict { kept: ConflictCopy }` from `recover_pending` (see C4).
  - Add a damaged-book variant with a reason, or a separate type used only by the list, so `InvalidBook` stays the single-book load error.
- The `ui/error_text.rs` match is exhaustive. `error.rs` documents deliberately not using `#[non_exhaustive]`, so the compiler forces a message for every new variant.
- Also update the tests that enumerate every variant: `error.rs` (`other_errors_have_a_message_without_paths_and_no_source`) and `error_text.rs:85-145`. These are hand-maintained arrays and will silently omit a new variant unless the author adds it. A compile-time guard would help, for example an exhaustive `fn all(e: Error)` match.

**C4. Recovery has only a `bool` result and no "keep both" outcome (FR-09).**
- `Library::recover_pending(id) -> Result<bool>`. The UI at `ui.rs:153-195` treats `Ok(true/false)` as "recovered or nothing pending" and any `Err` as "recovery stopped, record retained".
- A conflict-resolution outcome that preserves both versions needs a richer return, for example `enum RecoveryOutcome { NothingPending, Replayed, KeptBoth { .. } }`.
- Changing the type breaks `ui.rs:153`, the recovery smokes (`ui.rs:~600-647`, `failure_smoke.rs`) and about 10 journal tests, for example `journal.rs:707, 814, 939, 1034, 1173`. Those expect `Err(Conflict)` after a diverged destination. M4 will reverse that contract, so the tests must be rewritten deliberately, not patched to pass.

### Important

**I1. The codec is a `String` to `String` transform with no typed document.**
- `markdown.rs:7, 32` has `encode(&str) -> Result<String>` and `decode(&str) -> Result<String>`. `ChapterText.prose: String` (`manuscript.rs:12`) and `OpenedBook.markdown: Vec<String>` hold the content.
- A typed document model (FR-06) changes `ChapterText`, `Projection.text` and `Span` (`manuscript.rs`), `Manuscript::new`, which validates by calling `encode` and discarding the result (`manuscript.rs:102-110`), and `Manuscript::replace`.
- It also changes all the `replace*` signatures in `EditingSession` (lines 83-190). Those take `&str`, or offsets plus `&str`, and the session history stores text diffs.
- A plain `String` is, per the plan (R-04, R-13), the rework risk. The offset semantics (Unicode scalar values, virtual inter-chapter newline) must be frozen in M4 even if M5 consumes them.
- Recommendation: introduce the typed element enum behind `markdown::{decode,encode}` and keep the `String` projection API for the editor until M5. Do not change `EditingSession` signatures in M4.

**I2. Schema versioning is hard-wired to v1 with no unknown-version path.**
- `storage.rs:15` (`SCHEMA_VERSION = 1`) and `storage.rs:280`: `manifest.schema_version != SCHEMA_VERSION` returns `InvalidBook`.
- A newer-version book therefore reports "not a readable version 1 book" (`error.rs:84`), which is indistinguishable from damage. It would also be listed as "damaged" under C1.
- Fix: add a distinct `UnsupportedVersion { found }` (or a `DamageKind::UnsupportedVersion`). Lossless round-trip then means preserving unknown future fields, but `#[serde(deny_unknown_fields)]` (`storage.rs:22, 32, 41`) rejects them.
- Decide in the ADR: refuse with an explicit message, or preserve unknown keys with `toml::Table` flatten. Either way, define it in the spec. D-08 removes migration of existing data, not forward compatibility.
- The test `version_1_book_loads_without_rewriting_any_byte` (`storage.rs:684`) is the model for a golden-file round-trip test.

**I3. The journal is hard-wired to chapter files.**
- `journal.rs:18-19`: `JOURNAL_NAME = ".pending-save.toml"` and `LOCK_NAME`, with one intent file per book. The per-intent types are `ChapterDeletion`, `ChapterMerge` and `ChapterSplit`, plus the batch text save, all chapter-centric.
- "Generalised to any sidecar" (FR-08) means abstracting the destination from "chapter file" to a typed file reference.
- `StructuralCommand` (`structural_command.rs`, 35 lines) and the session's `Action` apply/revert (`editing_session.rs:24-31`) depend on these concrete types. Prefer a destination enum (`Destination::Chapter(Uuid) | Sidecar(SidecarKind)`) inside the journal rather than a trait object, since there is a closed set. See AGENTS.md section 2.2 and 2.3.
- **Needs a closer read:** I did not read `storage/journal/*`. The plan references the assessment's storage findings (critical 1, 3, important 4, 7) in `storage-assessment.md`. Reconcile against those before writing the spec.

**I4. `EditingSession` caches nothing but re-decodes every chapter on every edit.**
- `Manuscript::from_book(&self.book)` is called at `editing_session.rs:90, 109, 146, 160`, and each call runs `markdown::decode` on all chapters (`manuscript.rs:82-100`).
- A typed model that makes `decode` more expensive makes every keystroke slower, and the session is not yet wired to the editor.
- This is a test-visible risk for NFR-03. Record a baseline before M4 changes the codec.

**I5. UI error handling treats listing, recovery and open as the same string slot.**
- `ui.rs:61-95, 109-135, 153-195` write the result of listing, creating, opening and recovering into one `library_status` label through `tr_message(message(&error))`.
- Showing a damaged book (C1) needs a per-row state. A damaged row cannot be a plain open button. It needs a disabled or "details" state and an accessible description. The existing `Recovery required` suffix at `ui.rs:69-75` is the pattern: a string built from `has_pending_save`.
- That pattern silently collapses `Err` to a plain title (`_ =>` arm at `ui.rs:76`), which would hide a damaged book's lock-file error. Match the `Err` case explicitly.
- The window also calls `has_pending_save` once per book on every refresh, so a damaged book multiplies those filesystem reads. Fold it into the listing result (`LibraryEntry::PendingRecovery`).

**I6. The UI uses `Library::save` (single-chapter) and `OpenedBook::prose()`.**
- `ui.rs:184, 240`. A multi-chapter book yields `MultiChapterUnsupported`, so an M4 book with more than one chapter, or with sidecars, cannot be opened in the editor until M5/M6.
- Leave this unchanged in M4, and keep it covered. Do not expose chapter-creating operations in the UI before M6 (AGENTS.md section 3).

### Suggestion

- `Error` has 13 variants with no payload. Giving `DamageKind` a small closed enum keeps messages path-free. The existing path-leak test (`!message.contains('/')`) should cover the new variants too.
- `editing_session.rs` is 1400 lines, and about 1100 of them are tests (`mod tests` starts around line 270). Aggregate complexity is well under the 500 limit (AGENTS.md section 2.6). Splitting the test module before M4 would reduce churn when the 25-plus `manifest.chapters[0]` test sites change.
- Chapter-file naming is derived (`chapter_file(id)`) and also stored. M4 should decide whether the stored `file` field is redundant, and for sidecars store a typed reference instead of a free string.

## What was done well
- The `Error` layer is typed and exhaustive, never derived from message text. The message tests ensure no path leaks, which makes adding variants safe.
- `OpenedBook`, the per-book lock and `Conflict` detection are a sound base for the "keep both versions" recovery. The v1 "loads without rewriting any byte" test is a good model for golden tests.
- The session invalidates itself on storage failure (`requires_reopen`), which fits the data-safety rule. The GUI keeps the same recovery contract, so the UI stays unaware of the journal internals.

## Verdict
No code is under review here, so this is a pre-implementation assessment, not a merge verdict. Treat C1 to C4 as spec blockers: each needs an explicit design decision before implementation starts.

## Spec Inputs

**Components and files affected**
- `crates/stesura-core/src/storage.rs`: `Manifest`/`Book`/`Chapter`, `SCHEMA_VERSION`, `Library::list`, `manifest()` validation.
- `crates/stesura-core/src/storage/journal.rs` and `journal/*`: `JOURNAL_NAME`, `recover_pending`, `has_pending_save` and the `Conflict` sites. Also `metadata_change.rs` and `structural_command.rs`.
- `crates/stesura-core/src/markdown.rs` (codec) and `manuscript.rs` (`ChapterText`, `Projection`, `Manuscript::from_book`).
- `crates/stesura-core/src/error.rs` and `src/ui/error_text.rs`.
- `crates/stesura-core/src/editing_session.rs` (`Manuscript::from_book` at lines 90, 109, 146, 160; `manifest` access at 150, 161, 195-199).
- `src/ui.rs`: `refresh_library` (61-95), `open_book` (107-135), `recover_selected` (153-195), `enter_book` (183). Also `src/ui/failure_smoke.rs` and `src/ui/projected_group_smoke.rs`.

**Patterns to follow**
- Choose the error variant where the condition is detected, never from `io::ErrorKind` or message text. The UI matches on the variant and words its own message.
- Keep the exhaustive `match` with no `#[non_exhaustive]`.
- Keep `OpenedBook` as the baseline: mutations re-verify against disk under the per-book lock.
- Use a golden "loads without rewriting a byte" test per format feature, and a fault-injection test per journal step.
- New jobs get a new module (AGENTS.md section 2.2), for example a damage or listing module and a sidecar destination module.

**Anti-patterns to avoid**
- Do not collapse errors with `_ =>` or `?` in the listing (the `has_pending_save` collapse at `ui.rs:76` is the example).
- Do not add stringly-typed fields (`kind`, `format`, `file`) to the frozen model.
- Do not change `EditingSession` signatures in M4. Keep the `String` projection for M5 and M6.
- Do not make `Error::Conflict` mean two things.
- Do not quote paths or parser text in new error variants.

**Integration constraints**
- `Library::list` and `recover_pending` change their return types, which breaks `ui.rs` and the smokes. Decide the typed result shapes in the spec: a listing with damaged entries, and a recovery outcome carrying "kept both".
- `deny_unknown_fields` on `Book`/`Chapter`/`Manifest` conflicts with lossless round-trip of future fields.
- The offset model (Unicode scalar values, virtual inter-chapter newline, 50-entry history) must be frozen with the model.
- The GTK editor is single-chapter (`Library::save`, `prose()`), so M4 must not require UI changes beyond the listing and recovery messages.
- AGENTS.md section 3: no unsafe or incomplete operations in the UI, and no overwriting of external changes.
- OQ-19: the owner must approve the format ADR before M5 starts.

**Tech debt that blocks or complicates M4**
- `Library::list` aborts on the first damaged book (C1).
- Public manifest fields used at about 40 sites (C2).
- Single `Conflict` variant for two meanings (C3), and `recover_pending -> bool` (C4).
- Journal types tied to chapter files (I3), not yet reviewed in depth.
- Per-edit full-manuscript decode (I4).
- `editing_session.rs` is about 1400 lines, mostly tests.

**Test coverage baseline**

Counts are `#[test]` attributes per file. I ran nothing, so none of these are observed results.

| File | `#[test]` count |
|---|---|
| `editing_session.rs` | 29 |
| `journal.rs` | 19 |
| `storage.rs` | 15 |
| `deletion.rs` | 9 |
| `manuscript.rs` | 6 |
| `merge_change.rs` | 6 |
| `error.rs` | 3 |
| `metadata_change.rs` | 3 |
| `markdown.rs` | 2 |
| GTK app | none; exercised only by the `--smoke` run |

- Gaps against M4: there is no property-based round-trip test (MC-01), no listing test with a damaged book (MC-02), no unknown-version test, and no "keep both versions" test.
- `markdown.rs` has only two tests. The codec is the central M4 target, so it is the thinnest covered module.
- Existing journal tests assert `Err(Conflict)` on a diverged destination. Those become contract changes under FR-09.

**Open handoffs for the caller**
1. Persist this report to the path above.
2. The `evolving-agent` REFLECT lesson to persist: when assessing M4-style format changes, count `manifest.*` field accesses first, because a public-field model fans out across the UI smokes and session tests.
3. Ask a domain reviewer to read `storage/journal/*` against `storage-assessment.md` before the spec fixes the sidecar design (I3).