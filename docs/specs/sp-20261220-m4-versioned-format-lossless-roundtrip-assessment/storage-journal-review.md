I couldn't save the report to `/home/stesura-dev/stesura/docs/specs/sp-20261220-m4-versioned-format-lossless-roundtrip-assessment/storage-journal-review.md`. This role has no edit grant, so the report is below. Please persist it. I ran no builds or tests, and I did not run the evolving-agent BOOT or REFLECT steps; the proposed lessons are at the end.

# Storage and journal review for M4 (pre-implementation)

**Scope**: `crates/stesura-core/src/storage.rs` (715 lines), `storage/journal.rs` (1302), `journal/deletion.rs` (627), `journal/merge_change.rs` (332), `metadata_change.rs` (186), `structural_command.rs` (35). I read the full production paths for list, manifest, verify, intent staging, preflight, replay and recovery. I only skimmed the test bodies and `merge_change.rs`.

## Summary
The module is careful about data safety. Writes are atomic and durable, paths are validated, and the book lock is advisory. The journal is roll-forward and idempotent, with typed errors and strong per-operation interruption tests. It does not yet meet M4's four storage goals.
- **FR-08 (any sidecar):** the journal is hard-wired to chapter `.md` files. It also grows by an `Option` field per operation.
- **FR-09 (keep both versions):** `Conflict` only refuses and keeps the journal. Nothing preserves the losing version.
- **FR-10 (damaged book):** `list()` aborts on the first bad book.
- **FR-06/07 (format):** there is no format-version policy beyond `schema_version == 1`.

## Findings

### Critical (the feature cannot be built without addressing these)

**C1. `Library::list` hides the whole library on one damaged book** (FR-10)
- Location: `storage.rs:97-118`, line 106 (`books.push(self.manifest(id)?)`).
- One bad `book.toml`, symlink, or ID mismatch makes `list()` return `Err`. The test `broken_manifest_is_invalid_and_its_text_is_not_reported` (`storage.rs:590-600`) asserts this, and so does `unreadable_books_are_classified_and_left_unchanged` at about line 627 (`assert!(matches!(library.list(), Err(Error::InvalidBook)))`).
- Fix: return a typed listing of healthy entries and damaged entries.
  ```rust
  pub struct Listing { pub books: Vec<Manifest>, pub damaged: Vec<DamagedBook> }
  pub struct DamagedBook { pub id: Uuid, pub cause: Error /* Io excluded or kept */ }
  ```
  Keep the per-book error classification. Never include parser text or paths in `DamagedBook`.
- A failure of the `books` directory itself must still be an `Err`.
- Also separate "pending journal exists" (recoverable) from "damaged". Today `manifest()` ignores the journal, which is correct, but the listing should flag `has_pending_save`.
- Both listing tests above must be rewritten, not just extended. This is a deliberate behaviour change; call it out in the ADR.

**C2. Conflict handling refuses but never preserves the other version** (FR-09)
- Location: `journal.rs:557-563` (`check_destination`), 579-613 (`replay`), and the same pattern in the `deletion.rs` and `merge_change.rs` replays.
- A destination that is neither `before` nor `after` returns `Error::Conflict`. The journal and the external text stay on disk and recovery is blocked. `recover_pending` has no resolution path, so the book stays stuck until someone edits files by hand.
- `lock_book` also fails with `CorruptJournal` on any non-regular lock file, so that path can't be resolved by Stesura either.
- Fix: add an explicit resolution step. In `replay`, when the destination holds neither value, either:
  - return a typed conflict outcome naming the destinations, or
  - take a `ConflictPolicy::KeepBoth` argument.
- Under KeepBoth, durably write the external text to a sidecar. For example, keep the user's file in place and write the journal's `after` text next to it as a new retained artefact. Alternatively, move the external text to a recorded "conflict copy" and apply `after`. Both versions must then be listed and recoverable.
- Do this inside the intent, not as an ad-hoc cleanup, so interruption stays safe. Never delete retained data as a shortcut (AGENTS.md section 3).
- The owner must choose which version wins in place. That is an ADR question for MC-03.

**C3. The journal is chapter-text-only and not extensible to sidecars** (FR-08, R-13)
- Location: `journal.rs:36-72` (`Intent`, `ChapterWrite`), 512-555 (`preflight`), 579-613 (`replay`).
- The record mixes five shapes through optional fields `append`, `merge`, `delete`, `restore` plus `chapters`.
- Dispatch is an if-chain in both `preflight` and `replay`, repeated in each operation module. A new sidecar kind means editing `Intent`, `preflight`, `replay`, `stage_intent` and a new `replay_*` function.
- Mutual exclusion of the optional sections is not enforced in the type. An intent with both `merge` and `delete` set is accepted by the parser, and the first branch in the if-chain wins.
- `ChapterWrite` carries the old and new text as `String`s validated through the Markdown codec (`recorded_prose`). That is wrong for a non-Markdown sidecar such as TOML or JSON.
- Fix: replace the optional fields with a tagged enum, and generalise a write to a path-addressed file step.
  ```rust
  #[serde(tag = "kind")] enum Operation { Text{..}, Append{..}, Merge{..}, Delete{..}, Restore{..}, Sidecar{..} }
  struct FileWrite { path: BookRelativePath, before: Option<Vec<u8>>, after: Option<Vec<u8>> }
  ```
  - `BookRelativePath` is a validated newtype (no `..`, no absolute path, no symlink).
  - `Option` on `before` and `after` covers create and delete.
  - Replay becomes one loop over `FileWrite`s, with per-operation code reduced to "build the writes and the manifest transition".
- This is the `AGENTS.md` "new job gets a new module" case. Consider `journal/intent.rs` (record plus validation) and `journal/replay.rs` (the loop).
- A version bump of the journal is allowed, since D-08 says there is no migration.
- Do not drop the existing `version_1_journal_recovers_to_the_recorded_text` and `malformed_or_unknown_journal_is_preserved_without_writes` tests. Keep or consciously retire them in the ADR.

**C4. Fault injection exists only for the replay phase** (MC-02)
- Location: `journal.rs:577-613`, where the hook is `checkpoint: impl FnMut(usize) -> io::Result<()>`.
- `recover_pending` passes `|_| Ok(())` (line 165). Every test that injects a failure calls the private `replay` with its own closure.
- These steps have no injection points:
  - `stage_intent`: `prepared_file`, `persist_noclobber`, `sync_directory`.
  - `clear_intent`: `remove_file`, `sync_directory`.
  - `commit_manifest` (`storage.rs:251-271`): temp write, persist, sync.
  - `lock_book`.
  - the staged-but-unpersisted temp file inside `replay_chapter_write`.
  - the gap between the last destination and `clear_intent`.
- Fix: introduce one small injectable step sink. For example, an `Option<&dyn FaultPlan>` (`#[cfg(test)]`-only is acceptable) called with a typed `Step` enum, such as `IntentStaged`, `DestinationPersisted(i)`, `DestinationSynced(i)`, `ManifestPersisted` and `IntentCleared`.
- Then a test iterates `Step::all()`. For each step it fails, reopens, calls `recover_pending`, and asserts that exactly one of the old or new states exists, that no data is lost, and that the book is listable.
- Replace the numeric `usize` checkpoints with the enum. Per-operation tests today hard-code "both checkpoints" or "each durable write", which will rot silently when a step is added.
- Keep the hook out of the public API. `AGENTS.md` 2.3 warns against helpers that hide control flow, so keep the calls visible at each step.

### Important

**I1. `commit_manifest` is not journaled.** `storage.rs:251-271` writes `book.toml` alone and is atomic, so it is safe by itself.
- Format work adds sidecars that must stay consistent with the manifest, so a manifest-plus-sidecar change must go through the journal. Decide in the ADR which operations are single-file atomic and which are journaled.
- `verify` is called twice, before and after the temp file is prepared (lines 258 and 265), so a race between the two checks remains. A comment would help, but the real fix is to hold `lock_book`.
- Check that every `commit_manifest` caller holds the lock. The metadata paths call `lock_book` inconsistently as far as I read; confirm this before relying on it.

**I2. Format versioning is a single equality check.**
- Location: `storage.rs:20`, 280 (`schema_version != SCHEMA_VERSION`) and `journal.rs:17`, 513.
- The manifest uses `"novel"` and `"chapter"` string literals for `format` and `kind`. These are untyped strings; make them enums with `#[serde(deny_unknown_fields)]` consistency.
- FR-06/07: define the policy for newer and older versions. Per D-08 there is no migration, so an older version is refused. A newer-than-supported version must be refused with a distinct typed error (for example `UnsupportedVersion`), and the book left untouched. Today both give `InvalidBook`, so the damaged-book listing could not tell "too new" from "broken".
- Forward-compat unknown-field handling needs a decision. `Manifest` uses `deny_unknown_fields` on the journal records; confirm the manifest does too. If it does, the version check must happen before field validation, or a v2 manifest reports as corrupt rather than as unsupported.
- Add a golden fixture for v1 (`version_1_book_loads_without_rewriting_any_byte` exists, which is a good base) and a v2-refusal fixture.

**I3. Validation is duplicated across the journal and the manifest.**
- `chapter_title`, `recorded_title_is_valid`, the manifest chapter loop (`storage.rs:285-303`) and the `preflight` text branch each re-implement overlapping rules. The second-caller test applies.
- Move manifest invariants into one `Manifest::validate(&self, id)` (a method on the owner of the type). Use it from `manifest()` and from every journal `preflight`, so a sidecar entry cannot be accepted by one and rejected by the other.

**I4. `preflight` and `replay` are an if-chain that grows by one branch per operation** (`journal.rs:512-555`, 579-613). This is the visible symptom of C3. With a tagged `Operation` enum, an exhaustive `match` makes a new operation a compile error until it is handled, which is what `AGENTS.md` 2.6 asks for.

**I5. File size and responsibility.**
- `journal.rs` is 1302 lines, about half tests. It owns locking, intent IO, preflight, replay, save, append, split and merge orchestration.
- Move locking and intent IO to `journal/lock.rs` and `journal/intent.rs`. The aggregate cyclomatic complexity limit is 500 per file; I did not measure it. Disclose it rather than claim compliance.
- `split_chapter`, `merge_chapters` and `insert_with_journal` live in `journal.rs`, while their types live in `merge_change.rs`. Co-locate them.

**I6. Test baseline gaps against MC-01 and MC-02.**
- There are no property tests anywhere in the storage modules, only example tests, so MC-01 is a new capability. Check whether `proptest` is already in `Cargo.lock`. A new dependency needs approval under the `AGENTS.md` rules.
- Not covered:
  - interruption inside `stage_intent` (a half-written `.pending-save.toml`, or a temp file left over after a crash).
  - orphaned temp files (`prepared_file` leaves `NamedTempFile` residue in the book directory after a crash). They are never cleaned or reported, and the listing or recovery should state what it does about them.
  - concurrent two-process `lock_book` contention.
  - a crash between the last `persist` and `clear_intent`. The replay is idempotent, but it is asserted only for specific operations.
  - non-UTF-8 or large sidecar content. `regular_text` uses `read_to_string`, so a non-UTF-8 file is `Io`, not `InvalidBook`. That mapping is surprising for FR-10 classification.

### Suggestions
- `durable_create` (`storage.rs:347-354`) syncs the file but not its parent directory. Confirm that each caller calls `sync_directory`; a missing sync is invisible to tests.
- `sync_directory(parent)` after `persist_noclobber` is correct. Keep it in the generalised step.
- `Library::open` creates directories with `create_dir_all` before validating. That is fine, but it is worth a test with a symlinked `books` directory.
- Several public items (`has_pending_save`, `list`, `open`) lack `# Errors` Rustdoc sections, which `AGENTS.md` 2.1 requires for public APIs. The new listing API and recovery API should carry them from the start.

## What was done well
- Recovery is conservative and consistent. The journal holds old and new text, replay is idempotent, a destination matching neither value is never overwritten, and the journal is retained on conflict.
- Typed errors that never leak parser text (`.map_err(|_| Error::CorruptJournal)` with comments explaining why). Both the `Error` rustdoc and the code say which variant means what, which will make the FR-10 classification straightforward.
- The checkpoint tests exercise real replay after interruption for every structural operation, and the `version_1_*` fixture tests pin on-disk compatibility byte for byte. Both are good templates for the golden tests M4 needs.

## Verdict
This is a pre-implementation assessment, so there is no merge verdict. The four Critical items must be designed before coding. C3 (the journal's typed operation enum and path-addressed writes) should land first, because C2 and C4 build on it.

## Spec Inputs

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