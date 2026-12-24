I did not save the report file. This role has no file-write grant, so the report is below for you to save to `docs/specs/sp-20261220-m4-versioned-format-lossless-roundtrip-assessment/markdown-manuscript-review.md`. Findings are static only, with no builds or tests run. Line numbers refer to `crates/stesura-core/src/`.

# Pre-implementation review: `markdown.rs` and `manuscript.rs` (M4, FR-06/FR-07)

## Summary
`markdown.rs` (91 lines) is a prose-only escape codec, not a document model. It has no structure, no IDs, and no concept of emphasis, scenes, notes, anchors or Darlings. `manuscript.rs` (388 lines) is a `Vec<ChapterText { id, prose: String }>` plus a flat character projection. Both are small, well tested for what they do, and cleanly GTK-free.

M4 is therefore a replacement of the content representation, not an extension. The `String`-prose contract runs through `storage`, `journal`, `editing_session` and `projected_group`. The riskiest design question is FR-07: the current codec rejects unsupported source, and whole-book load inherits that rejection. That is incompatible with "preserved byte for byte" and with FR-10.

## Findings

### Critical (design blockers for M4)

1. **Rejection is the only strategy for unsupported content, so FR-07 is unmet.**
   - `markdown.rs:32-58`: `decode` returns `Error::UnsupportedText` for any source whose re-encoding differs. It never preserves content.
   - `storage.rs:163-168`: `Library::load` calls `decode` on every chapter. One chapter containing `# Heading`, `*x*` or a hand-edited line makes the whole book unloadable.
   - Combined with `journal.rs:24`, which maps decode failure to `CorruptJournal`, a single stray byte in a chapter blocks the book and its recovery.
   - Fix: introduce a typed block/inline model with an explicit `Unknown { raw: String }` node. Its raw bytes are emitted verbatim by `encode`.
   - Fix: `decode` must become total over valid UTF-8, and `Error::UnsupportedText` should apply only to edits (refusal), not to loading.
   - Fix: define a round-trip law `encode(decode(s)) == s` for every `s`, not only for canonical `s`.

2. **The "decode then re-encode and compare" oracle (`markdown.rs:55`) cannot support byte-for-byte preservation.**
   - It is canonical-form-only. Any alternate but valid spelling is rejected, for example `&#32;` versus a plain space, or `\.` versus `.`.
   - The decoder's escape rule accepts any `\x`, so the oracle is the only thing keeping it safe.
   - Fix: keep verbatim `raw` spans on parsed nodes. Alternatively, define the codec as source-preserving (a CST with trivia) and canonicalise only on edited nodes.
   - Decide this in the spec, because it determines whether the unchanged-chapter save path is a no-op. `save_chapter` already compares `next == opened.markdown[index]` at `storage.rs:~190`, so unchanged nodes must re-emit identical bytes.

3. **The prose-as-`String` contract is the integration seam.**
   - Direct callers of the codec:
     - `storage.rs:64`, `167`, `185`, `210`
     - `journal.rs:24`, `133`, `202`, `204`, `244`
     - `journal/deletion.rs:515`
   - `Manuscript::new` (`manuscript.rs:~118`) calls `markdown::encode` only to validate, discarding the result.
   - Offsets are Unicode scalar positions in plain prose (`Position.offset`, `Span`). Once inline markup, notes and anchors exist, the model must decide which offset space the editor sees:
     - markup-free "visible text" offsets plus a separate side table, or
     - source offsets.
   - This decision affects `Projection`, `replace`, `EditingSession` Undo and the GTK buffer mapping. It must be fixed before the model is frozen.

### Important

4. **No format version beyond the manifest's `schema_version`.**
   - Chapter `.md` files carry no marker, and `Manifest` is `deny_unknown_fields` (`storage.rs:41-47`).
   - D-08 allows breaking the format, so drop the old `schema_version = 1` compatibility test (`storage.rs:~684`) rather than carry it.
   - Bump the version once and document the freeze in `DEVELOPMENT.md`.
   - Decide where stable IDs for scenes, notes, anchors and Darlings live: in-file markers or sidecars. Sidecars are what FR-08 implies, and the journal is single-file/chapter-centric today.

5. **`Manuscript::replace` rewrites whole-chapter strings and has no structural awareness.** (`manuscript.rs:~165-190`)
   - `truncate` / `drain` / `replace_range` on prose would cut through markup or notes.
   - It also calls `encode(replacement)` on the replacement alone, which is meaningless for a node tree.
   - It documents itself as an "interim policy" (module doc, lines 3-4), so it is a known replace-in-place debt item.
   - Fix: operate on a tree with `(chapter, node path, offset)` and refuse edits that would split an atomic node (anchor, note marker), returning a typed error that the UI can turn into the FR-07 "explicit message".

6. **`resolve` (`manuscript.rs:~215`) is O(n) per call via `char_indices().chain().nth()`, plus linear scans in `position` and `offset`.**
   - It is fine today. It will not suit a long manuscript with a continuous per-keystroke edit path.
   - Do not propagate this pattern. Use a rope or chunk index, or at least cache span starts, in the new model.

7. **A single error variant covers distinct failures.**
   - `UnsupportedText` covers `\r`, NUL, and "not round-trippable".
   - Split it into refusing an edit (`UnsupportedContent { reason }`) and invalid input encoding, so FR-07 messages can be specific.
   - `error.rs` forbids paths and messages in variants (it is `Copy`-like and has only `Io` as a payload), so use fieldless enum reasons.

8. **Unused inconsistency in `encode`.**
   - The escape set (`markdown.rs:19-21`) is a hand list, with `.`, `)`, `-`, `+` escaped everywhere. This makes the files ugly for external editors.
   - It also means any user-authored real emphasis is "unsupported" today.
   - The new grammar must state which constructs are first-class and escape only when needed, since escaping everywhere is the lossless-but-unreadable choice.

### Suggestion

9. `encode` and `decode` are public functions with no `# Errors` Rustdoc (AGENTS.md 2.1). `ChapterText`, `Manuscript::chapters` and `project` are undocumented too.
10. `decode` mixes four `if let` branches in a loop (`markdown.rs:36-52`). That is acceptable at this size, but a tokenizer enum is warranted once nodes exist.
11. `Manuscript::new` validates by encoding every chapter, which is O(total text) on every construction. `EditingSession` calls `Manuscript::from_book` before each action (`editing_session.rs:90`, `109`, `146`, `160`), so this cost recurs per edit. The model should validate once at parse time and make invalid states unrepresentable.

## What was done well
- Offsets are consistently Unicode scalar values, and the tests cover emoji, combining marks and empty chapters (`manuscript.rs` tests).
- Edits are atomic. `replace` validates before mutating, and there is a test that failed edits leave the manuscript unchanged.
- Domain and storage are strictly separated from GTK, and the typed `Error` conventions (no paths in messages) are consistent.

## Test coverage baseline
- `markdown.rs`: 2 tests, both example-based. They cover 6 hand-picked round-trip strings and 5 rejected sources.
  - Gaps: no random or property cases, no CRLF-in-source case beyond one string, no invalid sequences such as lone `\` at EOF, no NUL, no huge input, and no adversarial `&#32;` / `&#9;` interactions.
- `manuscript.rs`: 5 tests covering projection, cross-chapter replace, invalid edits, end-of-chapter insertion and a storage round trip. None cover inline structure, as it does not exist yet.
- **Property and golden options with current dependencies:**
  - `Cargo.lock` contains none of proptest, quickcheck, insta or rand, so no property library is available offline. Adding one means vendoring it (`flatpak/prepare.sh`), updating the dependency audit (NFR-08) and getting owner approval.
  - Recommended without new dependencies:
    - A small seeded xorshift generator in `#[cfg(test)]` that produces random strings from a Unicode alphabet (ASCII punctuation, `\r`, NUL, combining marks, emoji, markup characters). It checks `decode(encode(x)) == x` and, for arbitrary sources, `encode(decode(s)) == s`.
    - A deterministic exhaustive enumeration of all strings up to length 4 over about 20 hostile characters, which is effectively a model-checking pass.
    - Golden files kept in-tree under `crates/stesura-core/tests/golden/*.md`, loaded with `include_str!` or `std::fs`, asserting byte equality after parse then serialise.
  - Add a proptest dev-dependency only if the owner approves vendoring. Otherwise the seeded generator is sufficient.

## Spec Inputs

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