# Consolidated assessment inputs — M4 versioned format

Per-module reports: markdown-manuscript-review.md, storage-journal-review.md, session-consumers-review.md (same directory).

## Spec Inputs (merged)

### markdown-manuscript


**Components and files affected**
- Replace: `markdown.rs` becomes a typed parser and serialiser. Likely split into submodules, with `model.rs` for the node tree and `markdown/` for the grammar.
- Rewrite: `manuscript.rs` (`ChapterText.prose`, `replace`, `Projection`, `Position`, `Span`).
- Call sites: `storage.rs` (`chapter_prose`, `load`, `save_chapter`, `append_chapter`, `OpenedBook.markdown`), `storage/journal.rs` (24, 117-133, 202-204, 244), `storage/journal/deletion.rs`, `editing_session.rs` and `editing_session/projected_group.rs`.
- `error.rs`: new variants and a reasoned split of `UnsupportedText`.
- Tests: add `crates/stesura-core/tests/golden/` (new directory).

**Patterns to follow**
- Fieldless typed errors without paths. Validate-before-mutate with nothing changed on failure. Scalar-offset positions keyed by stable UUID. Journal-backed multi-file writes. Rustdoc `# Errors` on public APIs.
- One module per nameable responsibility (AGENTS.md 2.2): parser, serialiser, model and offset index should be separate files.

**Anti-patterns to avoid**
- Encode-then-compare as the only validity check. Load-time rejection of a whole book for one chapter. Using `String` as the document type. Mapping any decode failure to `CorruptJournal`. Per-edit full re-encode and validation. Escaping every punctuation character everywhere.

**Integration constraints**
- Public signatures to keep or consciously break:
  - `markdown::{encode, decode}`
  - `OpenedBook::{prose, chapter_prose}`
  - `Library::{save, save_chapter, append_chapter, save_manuscript}`
  - `Manuscript::{from_book, new, project, replace, changed_chapters}`
- `OpenedBook.markdown: Vec<String>` is the conflict-detection baseline (`verify`). Raw bytes must stay the baseline so external-change detection (FR-09) keeps working, and the typed model should be derived from it.
- `schema_version` and `deny_unknown_fields` on `Manifest` mean new sidecar entries need a version bump (D-08 permits it).
- The GTK app uses the old single-chapter `Library::save` path (`prose()`), so the UI must be migrated or kept on a compatibility shim.
- The journal and every `Manuscript`-bearing history entry (50-action Undo) carry `Manuscript` clones. A heavier tree raises memory and clone cost.

**Tech debt that blocks or complicates the feature**
- The decoder rejects rather than preserves, so decide the preservation strategy (the `Unknown{raw}` node) first.
- The offset-space decision (visible-text offsets versus source offsets) must precede the model freeze.
- The interim `replace` policy, the O(n) `resolve`, and `Manuscript::new` validating by encoding.
- `UnsupportedText` is overloaded.
- Property test infrastructure is absent, so choose between the hand-rolled generator and an approved vendored crate before writing tests.

**Test coverage baseline**
- 7 tests across both files, all example-based, all on plain prose. There are no round-trip tests on arbitrary bytes, no golden files and no tests of unsupported-content preservation. FR-07 currently has a test that asserts the opposite behaviour (rejection, `unsupported_source_is_rejected`). That test must be rewritten, not deleted, under the "do not weaken assertions" rule.

## Verdict
Pre-implementation assessment, so no merge verdict applies. The plan-level concern is that FR-07 conflicts with the current reject-on-load design (Critical 1 and 2). The spec should resolve that conflict before tasks are cut.

## Proposed lessons for the evolving-agent writer (not persisted by this role)
- When reviewing Stesura content-model changes, check `Library::load` first. It decodes every chapter eagerly, so any new strictness becomes a whole-book failure that conflicts with the library-resilience requirement (FR-10).
- `Cargo.lock` has no property-test crates, so offer a seeded in-test generator as the offline default.

### storage-journal


**Components and files affected**
- `storage.rs`: `list`, `manifest`, `verify`, `commit_manifest`, `SCHEMA_VERSION`, the `Manifest`, `Book` and `Chapter` types.
- `storage/journal.rs`: `Intent`, `preflight`, `replay`, `recover_pending`, `stage_intent`, `clear_intent`, `lock_book`.
- `journal/deletion.rs`, `journal/merge_change.rs`: their intents must migrate to the new operation type.
- `metadata_change.rs` and `structural_command.rs`: callers only; check that they hold the lock.
- `error.rs`: new typed variants for the unsupported format version and for conflict resolution.
- `manuscript.rs`, `markdown.rs` (MC-01 round-trip), `editing_session.rs` (consumes recovery and the storage-failure state).
- `crates/stesura-gtk` or the application: `list()` callers and the recovery UI. The application translates `Error` per variant, so adding variants breaks its build until messages exist (by design).

**Patterns to follow**
- Roll-forward intent holding before and after values; idempotent replay; never overwrite an unrecognised destination.
- Typed errors chosen at the point of detection; parser text dropped.
- Per-step interruption tests with a reopen. Golden `version_1_*` byte-compare fixtures.
- Lock held in the function that begins access, with guard scope visible (AGENTS.md 2.4).
- Co-locate each operation's types, builder and replay in one module.

**Anti-patterns to avoid**
- More `Option` sections on `Intent` and more if-chain branches; a sidecar path built from user input; a string-typed `format` or `kind`.
- Validating the same manifest rule in two places.
- Deleting or moving retained text in conflict resolution without recording it in the intent.
- Keeping a numeric `usize` checkpoint contract.
- Reporting `list()` success while hiding damaged books.

**Integration constraints**
- `Library::list() -> Result<Vec<Manifest>>` is an existing public API. Changing it is a breaking change for the application, but D-08 allows breaking the on-disk format; document the API break in the same PR.
- `OpenedBook` is the caller baseline, and `verify` must still fail on any external change. Any sidecar read must be included in that baseline.
- The pending intent blocks load and mutation until `recover_pending` runs; keep that rule.
- Manifest ordering and UUIDs stay canonical, and chapter paths must not depend on title or order.
- M5 (editing session) starts only after the OQ-19 ADR is approved by the owner (MC-03). M7 is the first sidecar consumer.
- `Error` is deliberately not `#[non_exhaustive]`.

**Tech debt that blocks or complicates M4**
- C3 (optional-field `Intent` plus if-chain dispatch) must be refactored first or inside M4.
- No fault-injection mechanism outside replay (C4).
- `list()` all-or-nothing, with tests that assert it (C1).
- Untyped `format` and `kind` strings and the single-equality version check (I2).
- `journal.rs` at 1302 lines mixing locking, intent IO, orchestration and tests (I5).

**Test coverage baseline**
- Storage unit tests, all inline in `src/`. About 18 in `journal.rs`, about 9 in `deletion.rs`, and about 20 in `storage.rs`. Counts are approximate and I did not execute them.
- Present: per-operation interruption and recovery, conflict refusal, corrupt record handling, v1 golden load and journal recovery.
- Absent: property tests, interruption in staging, clearing and manifest commit, orphan temp files, conflict keep-both, damaged-book listing, newer-version refusal, concurrent-process locking.
- Not run in this review: `cargo test --locked --no-default-features`, clippy and fmt. I'd recommend `test-writer-fixer` run the baseline before M4 starts so test counts are recorded (R-07/R-08).

## Proposed lessons (for the authorized writer to persist)
1. When assessing Stesura storage for a format or journal change, check `Intent` optional sections and the `preflight`/`replay` if-chains first. They are where each new operation forces edits across files.
2. Existing storage tests assert `list()` fails on one bad book (`storage.rs` around lines 590 and 627). Any FR-10 change must rewrite them deliberately, so flag these in the spec.
3. This role has no edit grant, so return the report inline and state that it was not saved. (This repeats an earlier lesson.)

**Relevant paths:** `/home/stesura-dev/stesura/crates/stesura-core/src/storage.rs`, `/home/stesura-dev/stesura/crates/stesura-core/src/storage/journal.rs`, `/home/stesura-dev/stesura/crates/stesura-core/src/storage/journal/deletion.rs`, `/home/stesura-dev/stesura/crates/stesura-core/src/storage/journal/merge_change.rs`, `/home/stesura-dev/stesura/crates/stesura-core/src/error.rs`.

### session-consumers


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

## Cross-module concerns
- Library::load decodes every chapter eagerly: a stricter codec turns one bad chapter into a whole-book failure (FR-10 vs FR-07).
- Manifest/Chapter/Book have public fields, ~40 call sites across ui.rs, smokes and editing_session tests.
- storage.rs tests near lines 590 and 627 assert list() fails on a bad book; rewrite deliberately for FR-10.
- Journal Intent optional sections and preflight/replay if-chains need edits per new operation (FR-08 generalisation).
- No proptest/quickcheck in Cargo.lock: use seeded in-test generator plus exhaustive short-string enumeration; new crates need vendoring and owner approval.
