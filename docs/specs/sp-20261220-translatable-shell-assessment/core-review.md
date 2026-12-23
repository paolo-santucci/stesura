I did not save the report to `/home/stesura-dev/stesura/docs/specs/sp-20261220-translatable-shell-assessment/core-review.md`. My role is read-only and has no permission to write files, so the report is below for you to save.

# Core review for M2 (translatable, modular shell): `crates/stesura-core/`

**Evidence limits.** I read the code and ran `cargo test --locked -p stesura-core`, which gave 92 passed, 0 failed, 0 ignored. I did not compile the GUI. The GUI facts come from reading `src/ui.rs`, `src/ui/error_text.rs` and `.github/workflows/application.yml`.

## Summary

The core is in good shape for M2 after M1: it is GTK-free, has typed errors, and its writes are durable and verified. M2 can add a feature registry without touching the journal. Three gaps need decisions first. `Library` throws away its root path. The workspace has no `[features]` at all, so the "no optional feature" build has nothing to build yet. The GUI's `error_text` holds the only user-visible error wording as inline EN/IT pairs, and M2 will replace those with gettext.

## Answers to the specific questions

**(a) Library rooting and where `library.toml` lives.**
- `Library::open(root)` (`storage.rs:88-95`) creates `root` and `root/books`, checks both are real directories, and keeps only `books: PathBuf`. The root path is dropped.
- The GUI roots at `glib::user_data_dir()/stesura-development/library` (`src/ui.rs:492`). `Library::list` reads only `books/` and accepts only UUID-named entries, so a `root/library.toml` sibling would not be mistaken for a book.
- It would need a second field, `root: PathBuf`. `Library` is documented as "clones hold no cached state" and `Clone` is derived, so a stored path does not change that contract.
- Safe write: reuse `prepared_file(parent, bytes)`, which writes a `NamedTempFile` in the same directory and calls `sync_all`. Then call `temp.persist(root/library.toml)` and `sync_directory(root)`. This is the same pattern as `commit_manifest` (`storage.rs:251-271`).
- A single-file replace does not need a journal. The journal is for writes that span files. A registry write touches one file and is atomic through rename.
- Concurrency: `lock_book` locks per book, and there is no library-level lock. Two processes writing `library.toml` would be last-writer-wins. Either take an advisory lock on a `root/.library-lock` file the way `lock_book` does, or document the single-writer assumption. I suggest the lock, because it is about 10 lines and matches existing practice.
- Validation to copy from the manifest:
  - Read through a `regular_text`-style check that rejects symlinks and non-regular files (`storage.rs:340-345`).
  - Parse with `#[serde(deny_unknown_fields)]` and a `schema_version`, as `Manifest` does.
  - Map parse failure to a typed error and drop the parser message, because it quotes file text (comment at `storage.rs:276`).
- Unknown keys: `deny_unknown_fields` is the repo convention, and it makes the file fail closed. For a registry that a newer build may have written, rejecting loses all state. AGENTS.md §3 says to preserve unsupported data or reject explicitly.
  - Decision for the owner: treat an unknown feature ID inside a known schema as "retain and ignore" by storing states as a map keyed by ID. Treat an unknown schema version or unknown top-level key as an error. Do not rewrite the file in the second case.
- Corrupt file: do not auto-reset. Return a typed error and leave the file untouched, as `CorruptJournal` does. The application must decide between running with registry defaults for the session without writing, or stopping. Silent reset would discard user choices.
- Missing file: treat as defaults, and do not create it until the first change. That keeps `Library::open` free of new side effects on existing libraries.

**(b) Owner of a GTK-free feature registry.** A new module is warranted, as `crates/stesura-core/src/features.rs` or a `features/` directory.
- No existing module owns it. `storage` owns book layout, `editing_session` owns edit history, and `manuscript` and `markdown` are codecs. A registry is a distinct nameable responsibility, and AGENTS.md §2.2 asks for a new source file.
- Do not hang it on `Library`'s book API. The module should own:
  - the descriptor type: stable ID, label, description, default off, platforms;
  - the persisted state type and its (de)serialisation;
  - the action registry that hides a disabled feature's actions;
  - the pure `enabled`/`set` logic, testable without disk.
- Disk access should be a small `Library` method pair (`feature_state()` and `set_feature_state()`) in a sibling file under `storage/`. The `features` module stays I/O-free, and the dependency runs `storage` to `features` types only. Only the core and application layer should connect them.
- Labels and descriptions must not live in core as user text. Core should hold stable IDs and msgids, or neutral descriptors, and the GUI should translate them with gettext. This follows the same "words its own messages from the variant" principle that `error.rs` states.
- A cross-feature descriptor type belongs in `features.rs`. Individual optional features must not import each other or import the registry's internals.

**(c) Cargo features and the no-optional-feature build.**
- There is no `[features]` table anywhere. The CLAUDE.md note about a `gui` feature is stale: the workspace root `Cargo.toml` makes the GTK crate a normal dependency of `stesura`, and `stesura-core` has no features.
- Proposal for `crates/stesura-core/Cargo.toml`:
  - `[features] default = []`, plus one flag per optional feature. Each flag should enable no other flag, to meet "no inter-feature dependency".
  - Gate each feature's module with `#[cfg(feature = "x")]`. The registry must list only compiled-in features, so a disabled build offers no descriptor for a feature that does not exist.
  - The application crate forwards flags (`[features] x = ["stesura-core/x"]`) and defaults to the full set.
- Mind feature unification. Cargo enables the union of flags across workspace members. `cargo test --locked --workspace` therefore tests the unified set, not the "none" set, so a separate invocation is required.
  - Add the CI step `cargo test --locked -p stesura-core --no-default-features` and a matching `cargo build --locked --no-default-features` for the application. Run it with `-p` or `--workspace --no-default-features`, and watch that the `default-members = [".", "crates/stesura-core"]` setting does not re-enable features.
- M2 as planned has no real optional feature yet. R-17 says M2 adds the core-alone and no-feature builds, and M8 and M10 each add their own feature builds. M2 therefore needs at least one test double, such as a registry fixture, so the "omit a feature" path is exercised and not just compiled empty.
- Count matters: gated modules change the test count, so the counted gate (see (e)) needs to move with a documented count, not a silently lower one.

**(d) Errors and `error_text`.**
- `Error` is deliberately not `#[non_exhaustive]` (`error.rs`), and `message()` in `src/ui/error_text.rs` has no wildcard arm. Any new variant is a compile error in the application until it has a message, which is the intended safety.
- Recommended new variants, kept few and chosen where the condition is detected:
  - `InvalidRegistry` for an unreadable or invalid `library.toml` (parse failure, unknown schema, symlink or non-regular file). It parallels `InvalidBook`, so the text must not include a path or parser output.
  - `UnknownFeature` for a caller that names an ID not in the compiled-in registry. This could reuse `InvalidLocation`, but that variant's documented meaning is offsets, selections and chapter IDs, and its message says "position or chapter". A separate variant avoids a wrong message.
  - Writes reuse `Io`, `Serialization` and the existing durable-write path. Do not add a variant per I/O step.
- Required follow-ups for each variant: add the `Display` text in `error.rs`, add a case to the array in `other_errors_have_a_message_without_paths_and_no_source` (it lists every variant by hand and will not fail if you forget one), add the EN/IT pair in `error_text::message` and its `expected()` table (typed `[...; 13]`, so the compiler forces the new length).
- M2 moves those pairs to gettext. `error_text.rs` should keep the exhaustive `match` from variant to msgid, so the no-wildcard guarantee survives, and the English and Italian text should come from catalogs. The `expected()` test pins literal strings and will need rewriting. Decide whether it asserts msgids or catalog lookups.
- Note the existing `Message { english, italian }` struct and `tr_message`. Both disappear when gettext arrives.

**(e) Core test count and counted gate.**
- Counted CI gate (`application.yml:57-66`): sums `test result:` lines from `cargo test --locked -p stesura-core`, and requires `passed >= 67` and `ignored == 0`.
- Actual count: 92 passed, 0 ignored. The `67` floor was set before M1 and was not raised when M1 added tests (DEVELOPMENT.md records 67 to 92). The gate therefore has 25 tests of slack and would not catch deleting up to 25 tests. Raise it to the real count when M2 lands, and add the new registry tests to it.
- Per-file `#[test]` counts: `editing_session.rs` 29, `storage/journal.rs` 19, `storage.rs` 15, `journal/deletion.rs` 9, `manuscript.rs` 6, `journal/merge_change.rs` 6, `metadata_change.rs` 3, `error.rs` 3, `markdown.rs` 2. The sum is 92, which matches the run.
- The awk script reads `$4` and `$8` of each `test result:` line. It works for the current output format and is fragile if the harness output changes. It also adds up all test binaries, including the doctest line (0 passed).

## Findings

**Important**

1. `crates/stesura-core/src/storage.rs:82-95`. `Library` stores only `books`. A root-level `library.toml` has nowhere to be named.
   - Fix: add `root: PathBuf` and set it in `open`. Do not derive it with `self.books.parent()`: that re-derives an invariant the type already knows, and returns `Option`.
2. `crates/stesura-core/Cargo.toml`, workspace `Cargo.toml`. No `[features]` exists, so MC-02 "a build with no optional feature compiles and tests" is currently trivially true and tests nothing.
   - Fix: see (c). Add CI steps for the no-default-features builds, as separate invocations.
3. `.github/workflows/application.yml:65`. The counted gate threshold of 67 is 25 below the real count of 92, so the gate is much weaker than intended.
   - Fix: change to `test "$passed" -ge 92`, then raise it again by the number of new tests M2 adds.
4. `crates/stesura-core/src/storage.rs` is 715 lines and `editing_session.rs` is 1400. AGENTS.md §2.6 caps aggregate cyclomatic complexity at 500 per file. I did not measure it, so I cannot confirm compliance for either file.
   - Fix: put the registry I/O in `storage/library_state.rs` rather than growing `storage.rs`. Measure complexity before M2 closes, or disclose that it was not measured.
5. `src/ui.rs` is 658 lines and mixes the library view, editor, recovery, autosave, CSS, window building and `run()`, with 28 inline `tr(` calls (about 40 across `src/ui`). It is the M2 split target, and the string replacement is entangled with it.
   - Fix: do the split before or in the same wave as the gettext migration, so each string moves only once. Keep the `--smoke` output identical (MC-02).
6. Language selection is a hand-rolled `italian()` that checks `glib::language_names().first()` for an `it` prefix (`ui.rs:20-24`). It supports exactly two languages and no plurals.
   - Fix: replaced entirely by `gettext`/`ngettext` with `setlocale` and `bindtextdomain` done once at startup. Confirm the Flatpak installs `.mo` under the locale directory the code binds to.

**Suggestion**

7. `storage.rs:340-345` and `directory()` return `Error::InvalidBook` for any non-regular file. For `library.toml` that variant would mislead a user. Use the new `InvalidRegistry` variant.
8. `Library::open` has no test for a pre-existing `library.toml`. Add tests alongside the registry work, listed in the coverage section.
9. `error.rs` test `other_errors_have_a_message_without_paths_and_no_source` lists variants by hand. A new variant that is not added there still compiles. Add each new variant, or make the test build the list from a macro-free `match`.
10. `prepared_file` is private to `storage.rs`. A registry file in a sibling module under `storage/` can reach it through `use super::prepared_file`. Do not copy it (second-caller test, AGENTS.md §2.2).

## What was done well

- Durable write primitives (`prepared_file`, `durable_create`, `sync_directory`) are small, correct and ready to reuse. The re-verify before and after staging in `save_chapter` and `commit_manifest` is a sound pattern.
- `error.rs` is a good template: variants chosen at the detection site, no text from parsers or OS reaching users, and a no-wildcard `match` in the application that forces a message for every new variant.
- Parse hygiene is consistent: `deny_unknown_fields` on every persisted struct, parser messages dropped, schema version checked, symlinks and non-regular files rejected.

**Verdict: APPROVE WITH NOTES.** This is a pre-implementation assessment, not a merge review. There are no Critical findings.

## Spec Inputs

**Components and files affected**
- New: `crates/stesura-core/src/features.rs` (descriptor, state and action registry, I/O-free) and `crates/stesura-core/src/storage/library_state.rs` (read and write `library.toml`).
- Edited: `crates/stesura-core/src/lib.rs` (add `pub mod features`), `storage.rs` (add `root`, wire the new submodule), `error.rs` (new variants), `crates/stesura-core/Cargo.toml` (`[features]`), workspace `Cargo.toml` and the application `Cargo.toml` (forwarded flags).
- GUI side, outside this module but coupled: `src/ui.rs` and `src/ui/error_text.rs` (split and gettext), `data/*.desktop` and `*.metainfo.xml` (translation), a new `po/` directory (does not exist yet), `flatpak/` (install `.mo`), `.github/workflows/application.yml` (counted gate, no-default-features steps, keyboard smoke, cargo-deny).

**Patterns to follow**
- Persisted structs use `#[serde(deny_unknown_fields)]` plus `schema_version`; parser messages are dropped.
- Atomic write by `prepared_file`, `persist`, `sync_directory`, and re-verify around the staging.
- A new job gets a new module (AGENTS.md §2.2). Keep disk access in `storage`, and keep core free of user-visible text.
- The exhaustive, wildcard-free `match` from `Error` to message.

**Anti-patterns to avoid**
- Deriving the root with `books.parent()`, or hiding the registry path in a helper (AGENTS.md §2.3).
- Reusing `InvalidBook` or `InvalidLocation` for registry failures.
- One Cargo feature depending on another, or the registry listing features that were compiled out.
- Auto-resetting a corrupt `library.toml`.
- Adding more `tr()` pairs while the split and gettext work is in flight.

**Integration constraints**
- `Library` is `Clone`, holds no cached state, and each operation verifies disk. The registry should follow that: read on demand, with no in-memory copy that can go stale. If the GUI caches state, it must refresh after writes.
- The `books/` directory scan ignores non-UUID names, so `library.toml` and `.library-lock` at the root are safe. No journal change is needed.
- `stesura-core` must stay GTK-free (CI step "Core stays GTK-free") and must build for `aarch64-linux-android`. `gettext-rs` must therefore be a dependency of the application crate only. If a core feature needs `gettext-rs`, that breaks the Android build and the GTK-free check.
- The GUI today uses `Library` directly: `list`, `create`, `load`, `save`, `has_pending_save` and `recover_pending`. It does not use `EditingSession` or `Manuscript` (see CLAUDE.md). Registry hiding of actions needs a GUI-side adapter that reads the core state. Hiding must never hide content (FR-04).
- Library root for development is `glib::user_data_dir()/stesura-development/library`, set in `run()` only. The Flatpak and smoke paths pass a temp dir.

**Tech debt that blocks or complicates**
- Library root is not stored (finding 1). Fix first, it is small.
- No `[features]` anywhere, and no real optional feature to exercise the no-feature build until M8 and M10 (finding 2).
- The `ui.rs` split and gettext migration touch the same lines (finding 5).
- Counted-gate slack of 25 (finding 3).
- Cyclomatic complexity per file was never measured (finding 4).
- The CLAUDE.md `gui` feature description is stale and should be updated in the same commit as the new features.

**Test coverage baseline**
- Core: 92 passed, 0 ignored, as run on this host. CI gate floor is 67.
- No core tests exist for any registry behaviour. Required new tests:
  - Missing file gives defaults.
  - Roundtrip set and get.
  - Unknown feature ID is retained and ignored, with the file unchanged.
  - Unknown schema version and unknown top-level key are rejected, with the file unchanged.
  - Malformed TOML gives the new error and does not echo content.
  - Symlinked or non-regular `library.toml` is rejected.
  - A disabled feature's actions are absent while book content is untouched.
  - Interrupted write leaves the old file or the new file, never a partial file.
  - Concurrent writers through two `Library` handles are serialized.
  - Unicode labels and descriptors pass through the translation layer unchanged.
  - The no-default-features build passes its own tests.
- GUI: the application tests and `--smoke` run only in CI (GTK 4.22). I verified none of them on this host (GTK 4.14).

**Questions for the caller or owner**
1. Unknown feature IDs in `library.toml`: retain and ignore (my recommendation), or reject?
2. On a corrupt `library.toml`, should the app run with defaults without writing, or refuse to start?
3. Should core store msgids only, or neutral English descriptors that the GUI maps to msgids?
4. Is a library-level lock acceptable, or do you accept a documented single-writer assumption for `library.toml`?

**Memory lesson to persist (proposed, not saved):** when asked to review Stesura core for a feature that needs files at the library root, check that `Library::open` keeps only `books` and not `root` (`storage.rs:82-95`), because a root-level state file has nowhere to be named until that changes.