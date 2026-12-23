I have not saved the report. I'm a read-only reviewer, and the project rules say not to write report files. The full report is below for you to save at `/home/stesura-dev/stesura/docs/specs/sp-20261222-m4-adr15-rework-assessment/markdown-document-review.md`. I made no edits.

I read the code statically in `/home/stesura-dev/stesura-m4rework` and ran no tests or lints. The complexity figures are keyword-count estimates, not tool output.

# Review: markdown codec and document model against ADR-15 (revised 2026-12-22)

## Summary
The module is a well-structured, total and lossless codec with strong round-trip properties: parse-then-serialise is the identity, and every typed construct has exactly one spelling. It implements the first text of ADR-15 faithfully. The revised ADR changes the grammar in five places (bold, sections, generic span, verse stanzas, placeholder text). Three of those change the model's shape, so the rework is a model change before it is a parser change. Complexity per file is low risk.

## Findings

### Critical (design decisions to settle before the spec is written)

**C1. Section identity does not fit the current `Block` enum.**
- Where: `document/model.rs:163-170`, `markdown/parse.rs:97-139`, `document/book.rs:30,335`, `document/edit.rs:226,254,320`, `document/offsets.rs:57-100`.
- Today a section break is `Block::SceneBreak(SceneId)`, spelled `*** {#s-<uuid>}`. The ADR needs three things:
  - a bare `***` boundary without an id;
  - a marker paragraph `[]{#s-<uuid>}` at chapter start or directly after `***`;
  - a marker that occupies no offset (item 4).
- If the marker becomes its own `Block`, a zero-width block breaks the "blocks joined by one `\n`" arithmetic in `visible_text`, `offsets()`, `locate` and `edit.rs::block_len`. I recommend carrying the marker as data instead of as a block.
  - `Body` gets `first_section: SectionMark`.
  - `Block::SectionBreak(SectionMark)` becomes atomic with one U+FFFC.
  - `SectionMark` is `Unmarked | Marked(SectionId)`, plus a representation of a duplicate.
- Offsets and edit arithmetic then stay unchanged. Only the serialiser emits `***\n\n[]{#s-..}`.
- Rename `SceneId` and `SceneBreak` to `SectionId` and `SectionBreak`. About 60 references, mostly tests: `book.rs`, `parse.rs`, `text_save.rs`, `append.rs`.

**C2. Duplicate section identifiers: the parser now has to keep both boundaries typed.**
- Today `parse_block` demotes the second occurrence to `Unknown` (`parse.rs:79-95`), and `book.rs::demote_block` does the same across chapters. `Body::new` rejects duplicates (`model.rs:293`, `check_identifiers_unique`).
- Item 5 says both boundaries stay and the first keeps the id. The second gets a new id and a copy of the section data at the first edit, with a notice.
- This needs an explicit "duplicate, pending reassignment" state in `SectionMark`, or a new `Body` invariant that allows it for sections only.
- It also needs a way to report the notice. I suggest a pure `Body::section_issues()` (duplicates, bare breaks) and a `section_ids()` listing for the storage wave to use for "marker missing, data kept and listed".
- Anchors and placeholders keep the current demote-to-unknown behaviour, because the ADR does not change it. The spec should say so.

**C3. Verse stanza and the paragraph model.**
- Today each `| line` is a separate `Poetry` paragraph separated by a blank line, and a multi-line segment is always unknown (`parse.rs:101-103`, rule 1).
- ADR item 2: one stanza is one block of consecutive `| ` lines.
- If stanzas were just consecutive `Poetry` paragraphs, two stanzas and one stanza could not be told apart, and the round trip would break. The model therefore needs a stanza grouping, for example `Block::Verse(Vec<Paragraph>)`, or a "continues previous" flag.
- The visible text is unchanged: lines joined by `\n`, the same as today's blocks.
- It touches the paragraph split in `edit.rs::assemble` and `paragraph_block` (a typed `\n` inside a stanza adds a line to that stanza). It also touches `offsets.rs` and `canonical.rs`.
- The spec must settle three open questions:
  - the bare `|` empty line (the current rule 4 special case);
  - leading spaces after `| `, which Pandoc treats as indentation;
  - a line starting with a space as a continuation line.

**C4. Placeholder: `Inline::Placeholder(PlaceholderId)` becomes id plus reminder text.**
- Where: `model.rs:154`, `inline.rs::identifier` (503-517), `serialise.rs:90-91`, `offsets.rs` (U+FFFC rule), `parse.rs::keep_first_identifiers`, `book.rs::demote_inlines`.
- The new spelling is `[reminder]{#p-<uuid> .placeholder}`.
- `identifier()` today matches only an attribute that is exactly `#p-<uuid>`. It needs a small attribute tokeniser.
- The text must not hold `\n`, `\r`, NUL or U+FFFC, must be escaped like prose, and counts as one U+FFFC. Whether an empty reminder is legal is undecided. It would collide with the anchor shape `[]{#a-..}`, so the spec must decide.
- `PlaceholderRecord`, `BookDocument::placeholders` and `set_placeholders` disappear (ADR item 6, item 10). The `resolved` flag has no home in the ADR, because resolving deletes the span. Callers are listed under "Integration contracts" below.

### Important

**I1. Bold and bold-italic need delimiter-run logic.**
- Where: `Mark` at `model.rs:93-102`, `inline.rs::star` (314-329) and `marked` (488), `serialise.rs:91-110`, `edit.rs::flatten` and `Item`.
- `**x**` is currently an unknown inline (`inline.rs:313-321`, "Strong taken whole"). `***x***` must be typed too.
- Add `Mark::Strong`. Pick one canonical nesting for bold-italic. `Strong(Emphasis(x))` is natural, but the ADR does not say which, and Pandoc 3.15 must confirm how it reads `***x***`.
- `validate_marked` forbids a mark nested in itself and adjacent same marks. Strong and Emphasis nesting is now legal, so the invariant has to be re-expressed.
- Closing-run ambiguity (`**a *b***`, `*a **b***`) is the risk. It must be pinned by goldens and by extending `properties.rs` law 1, which generates typed bodies.
- `Mark` is `Copy` and is used as a `Vec<Mark>` stack in `edit.rs`. Keep the four marks `Copy`.

**I2. The generic span `[text]{attrs}` is a new `Inline` kind.**
- Today an unknown attribute freezes the whole bracket as an unknown inline (`inline.rs:380-392`, which returns `(len, None)`).
- ADR item 3 wants a typed span that keeps its attribute bytes verbatim, with editable inner text.
- Add an `Inline::Span` variant. Do not make `Mark` non-`Copy`. `edit.rs` needs a wrapper enum for its mark stack, `Mark | Span(attrs)`.
- A span has zero visible width, like a mark.
- Validate the attribute bytes so reparse is stable: no newline, bounded length (the existing `MAX_ATTRIBUTE_LEN` of 256), and a rule for quoted `}`. `.underline`, `.flush`, `#a-`, `#p- .placeholder` and `#s-` must be matched first, and an exact attribute match must win over the generic span.
- Put attribute handling in a new module, `markdown/attributes.rs`, per the AGENTS.md rule that a new job gets a new module. `inline.rs::bracket` is already the most branched function.

**I3. The escape table was written against CommonMark, but the reference reader is now Pandoc.**
- Where: `markdown/escape.rs:99-140` (`RULES`).
- Item 2 says "Everything Stesura writes is valid for that reader". With Pandoc's default extensions the table can let prose be read as markup. Candidates, which the conformance test will confirm or refute:
  - `~x~` subscript and `^x^` superscript. Only `~~` adjacency is escaped today.
  - `$...$` TeX math, `@name` citations and `^[` inline notes.
  - Fancy list markers `A.`, `a)`, `(i)` and `i.` at paragraph start. Only ASCII digits are handled (`AfterLeadingDigits`).
  - A leading `%` (title block) or `---` (YAML block) at the start of a chapter or a note body.
  - A `:` or `|` mid-text in a line-block context.
- Treat these as test-driven findings. The spec should require a table review driven by the Pandoc oracle (see T1), not by hand.

**I4. Single-purpose hard-coded spellings in three places.**
- `format!("[]{{#p-{}}}")` and `format!("[]{{#a-{}}}")` appear in `serialise.rs:90-91`, `parse.rs::keep_first_identifiers` (245-268) and `book.rs::demote_inlines` (317-368). The scene spelling appears in `serialise.rs:28`, `book.rs:335` and tests.
- The comments admit this ("Spelling of serialise.rs..., a test pins it").
- This meets the rule-of-three under clean-code. Expose one spelling function per node in `serialise.rs` (`pub(crate)`) and have demotion call it. With placeholder text and section markers the duplication would grow, and the placeholder demotion would silently lose its text.
- `book.rs::demote_body` and `demote_inlines` also duplicate `parse.rs::keep_first_identifiers`. Extract one demotion walk if the rework touches both.

**I5. Sidecar and record types still live in the document model.**
- Where: `document/records.rs:1-172`, `book.rs:41-48,166-221`.
- `Note.target: NoteTarget {Book, Chapter, Anchor}` needs a `Section(SectionId)` variant.
- `DarlingOrigin` is `{chapter, anchor}` today. The ADR wants chapter, section and nearby words, and no anchor.
- Notes and Darlings need a stored order value (item 7). A new `SectionRecord` is needed for `sections/<id>.md` (header data plus card-note `Body`), and a loose-card record for `loose/`.
- `check_in_text_ids` (`book.rs:262`) enforces uniqueness of in-text ids across chapters, note bodies and Darling bodies. The ADR adds card-note bodies and loose bodies, so decide whether the book-wide invariant extends to them.
- The public mutators `set_notes` and `set_darlings` re-validate the whole book on every call, which is O(book). That is fine now, but check it against the 1.0 performance gates.

**I6. Pandoc conformance is not wired in CI.**
- `.github` has no Pandoc reference. `container/Containerfile` and `container/smoke-test.sh` do mention it, and the repository has the Pandoc manual under `docs/references/pandoc/`.
- The required "sample file through real Pandoc" test needs a CI path.
- A test that silently skips when Pandoc is missing is a quiet failure. Use an environment gate such as `STESURA_REQUIRE_PANDOC=1` in the workflow, so a missing binary fails there.

### Suggestions
- **S1.** `canonical.rs` re-parses a single block after serialising it to decide canonicality. That is correct, and it keeps one grammar. Stanzas and span or marker edits must keep going through it. A marker edit must still return `ProtectedContent` (`Error`) when the result would read as another shape. `canonical_block` takes a `Block`, so a stanza block must be accepted as one block.
- **S2.** `Body::into_single_block` panics on contract violation. It is documented and fine. Check it still holds once `first_section` exists.
- **S3.** `ParagraphStyle::Poetry`: if C3 introduces a stanza block, `Poetry` may become redundant. Do not keep both representations.
- **S4.** `document.rs` still says "the public export is pending" while `markdown` is `pub` (`lib.rs`). `parse_body` therefore returns a type nobody outside the crate can name. Decide in the spec whether the document module becomes `pub` in this rework, or stays closed until M5.
- **S5.** ADR item 10: `markdown::encode`/`decode` and `ChapterText` are already gone from this module (no matches in the worktree). Only `Error::Conflict`, `UnsupportedText`, `Library::list` and `recover_pending` remain, and those are not in this module's scope.

## Gap table: current code against ADR-15 items 1-10 (this module only)

| Item | Current | Required change |
|---|---|---|
| 1 schema 2, `toml_edit` | `toml` only (`crates/stesura-core/Cargo.toml`) | Not this module (storage wave). No `toml_edit` dependency yet. |
| 2 dialect | Italic only; `**x**` unknown; `_x_` unknown (kept); underline, strike, flush OK; poetry per line | Add Strong and `***x***`. Verse stanza block. Bare `***` becomes a section break. Placeholder text. |
| 3 canonical or unknown | Already identity-preserving | Add the typed generic span keeping attribute bytes (I2). |
| 4 offsets | One U+FFFC per scene, anchor, placeholder, unknown block | Unchanged if C1's data approach is used. The placeholder's text is excluded. Marker is zero-width. |
| 5 sections | `*** {#s-uuid}` only, with no id on the first section; bare `***` is unknown | C1 and C2. |
| 6 ids and inline items | Placeholder is `[]{#p-uuid}` plus a record | C4. Remove `PlaceholderRecord`. |
| 7 layout | Notes and Darlings via sidecar | Model types for section, loose and ordered records (I5). The file I/O is the storage wave. |
| 8, 9 journal, recovery | Not here | Not this module. |
| 10 API breaks | `encode`/`decode` and `ChapterText` already removed | Placeholder record moves into the model (C4). |

## Integration contracts other modules depend on

**Public items of `markdown`:**
- `parse_body`, `parse_chapter`, `serialise_body`, `serialise_chapter`, and `pub(crate) canonical_block`.
- Callers:
  - `storage.rs` (`parse_body`, `parse_chapter`, `serialise_*`)
  - `storage/journal.rs` (`parse_chapter`)
  - `storage/journal/text_save.rs` (`serialise_body`, `serialise_chapter`)
  - `storage/journal/append.rs` (`parse_chapter`, `serialise_chapter`)
  - `storage/journal/merge_change.rs` (`parse_body`, `serialise_body`)
  - `manuscript.rs`, `fault_matrix.rs`, `switchover_tests.rs` (tests)
  - `document/edit.rs` (through `canonical_block`)
- The GTK shell in `src/` does not import any of them. The "GTK editor adapted at call sites only" requirement therefore costs nothing in this module.

**Public items of `document`:**
- `BookDocument`, `Darling`, `DarlingOrigin`, `Note`, `NoteTarget`, `PlaceholderRecord` (`pub(crate)`).
- `model::{Body, Block, Inline, Mark, Paragraph, ParagraphStyle, LineEnding, ChapterDocument, UnknownBlock, UnknownInline, SceneId, AnchorId, PlaceholderId, NoteId, DarlingId}`.
- Methods `Body::{new, split, merged, replace, visible_text, offsets, is_plain_prose}` and `OffsetIndex::{len, locate, offset_of}`.
- Heaviest consumers:
  - `storage.rs`: `is_plain_prose` (lines 87 and 280, the single-chapter GUI save guard), `read_placeholders` (382), `NoteTarget` and `DarlingOrigin` use.
  - `storage/journal/{text_save,append,merge_change,fault_matrix}.rs`: placeholders, scene breaks in tests.
  - `manuscript.rs` and `editing_session*`: `ChapterDocument`, `visible_text`, `len`, `replace`.
- `Body::replace`, `split` and `merged` are the editing entry points for M5. Stanza and section changes alter their semantics, and `Manuscript` offsets must not shift.

## Tech debt that complicates the rework
1. `edit.rs` (955 lines; about 546 of production code) is the highest-risk file. It has its own flatten/rebuild pipeline that duplicates mark-nesting knowledge from `model.rs::validate_inlines` and the parser. Adding Strong, Span and stanzas touches `flatten`, `build_inlines`, `trim_mark_edges` and `assemble`. Expect most of the new work, and most of the new bugs, here.
2. `markdown/properties.rs` (808 lines of generators and laws) is test-only but encodes the current grammar (`SceneBreak` generation, 23 golden file includes, token alphabet with `*** {#s-`). Every law must be regenerated for the new node kinds. Non-vacuity checks (`kinds()`) need new kinds listed, or the properties pass vacuously.
3. The hard-coded duplicated spellings (I4).
4. `Mark` plus nested-same-mark invariants are expressed in three places: `model.rs::validate_marked`, `inline.rs::marked`, and `edit.rs::trim_mark_edges` / `build_inlines`.
5. The comment "spec 5.2.2" and "spec 5.2.3" references in `parse.rs`, `inline.rs` and `escape.rs` point to the old SP-spec M4 grammar. The ADR requires that grammar to be updated in the same commits, so these references will go stale.

## Test coverage baseline and retargeting
- **Counts of `#[test]` per file:** `parse` 20, `inline` 7 (table-driven), `serialise` 8, `escape` 5, `canonical` 3, `properties` 12, `performance` 5, `model` 8, `book` 11, `edit` 26, `offsets` 9, `records` 5. Several are table-driven, so the real case count is higher.
- **Golden files** (23 under `crates/stesura-core/tests/golden/chapters/`).
  - Retarget: `scene_break.md`, `poetry.md`, `placeholder.md`, `anchor.md`, `emphasis.md`, `nested_marks.md`, `flush.md`.
  - Add: `bold.md`, `bold_italic.md`, `section_marker.md`, `bare_section_break.md`, `duplicate_section.md`, `generic_span.md`, `verse_stanza.md`, `placeholder_text.md`, and Pandoc-visible cases such as `~x~`, `A. `, `$x$`, `%`.
  - `foreign_*` goldens stay, except that a bare `***` (it is in the rule-3 list at `parse.rs:344-380`) moves from unknown to typed.
- **Tests that assert removed behaviour** and must be retargeted:
  - `parse.rs`: `non_canonical_scene_breaks_are_unknown_blocks` (the bare `***` case), `canonical_scene_break_is_typed`, `repeated_identifiers_keep_the_first_occurrence_typed`, `bar_without_content_after_space_*`, `poetry_takes_the_text_after_bar_and_space`.
  - `inline.rs`: `foreign_and_malformed_constructs_are_exactly_one_unknown_inline` (the `**x**` row, lines 672-674) and `non_canonical_spellings...` (`*a**b*`, 708).
  - `serialise.rs`: `every_inline_kind_has_its_canonical_spelling` and `every_block_kind_...` (scene spelling, 198).
  - `edit.rs`: `only_the_separator_next_to_a_scene_break_is_protected`, `covering_a_scene_break_removes_exactly_it`, `a_scene_break_survives_edits_next_to_it`.
  - `book.rs`: demotion tests (scene raw spelling, 633) and placeholder record tests.
  - `storage.rs`, `fault_matrix.rs`, `text_save.rs`: placeholder record fixtures.
- **Gaps with no test today:**
  - No oracle test against a real reader (T1).
  - No test of Unicode edge cases in attribute bytes.
  - No test that a duplicate section marker survives parse, serialise and parse unchanged.
  - No test for "unchanged file is never rewritten" at the codec level beyond law 2. Add it for every new construct.
- **T1: Pandoc oracle.**
  - Run `pandoc -f markdown -t json` (pinned to 3.15) over every golden and over a generated typed corpus.
  - Compare against an expected AST that is derived from the model, or against committed `.json` files.
  - Also compare Pandoc's plain-text flattening with `visible_text` (markers and break glyphs excluded) for generated typed bodies. This catches escape-table gaps (I3) mechanically.
- **Execution caveat:** none of the rework tests could be run in this review. All statements about test content come from reading the files.

## Per-file cyclomatic complexity risk (AGENTS.md cap: 500 per file)
Keyword counts (`if`, `match`, `while`, `for`, `&&`, `||`, `=>`), tests included, so they overstate production complexity. No tool was run.

| File | Lines | Branch count (est.) | Risk |
|---|---|---|---|
| `edit.rs` | 955 | 98 | medium: biggest growth expected |
| `properties.rs` | 808 | 103 | low (test-only) |
| `inline.rs` | 775 | 90 | medium: spans and bold land here, so split `attributes.rs` |
| `book.rs` | 723 | 55 | low; shrinks when placeholder records go |
| `parse.rs` | 593 | 62 | low-medium: section and stanza rules |
| `model.rs` | 600 | 36 | low |
| `escape.rs` | 476 | 48 | low |
| `offsets.rs` | 440 | 29 | low |
| `serialise.rs` | 264 | 21 | low |
| `records.rs` | 172 | 6 | low |

Every file is far below 500, with the largest estimate about 100. Disclosure: this is an estimate without tooling. The nesting limit (three levels) is more likely than the file cap to bite in `inline.rs::bracket` and `edit.rs::assemble`.

## What was done well
- The totality and identity discipline is rigorous: `parse_body` is total, the fallback keeps all bytes, `canonical_block` reuses the codec instead of a second grammar, and the properties file asserts both laws under hostile alphabets.
- A single escape table (`RULES`) is read by both the parser and the serialiser, so the two cannot drift. `escape.rs` tests prove that every output is canonical and decodes back.
- Construction invariants live in the type constructors (`Paragraph::new`, `Body::new`), and `UnknownInline` and `UnknownBlock` are crate-private to build. This makes the "typed only when canonical" rule enforceable.

## Verdict
**APPROVE WITH NOTES** for the current code as a baseline for the rework. Before the spec is final, resolve C1 to C4. The model-shape decisions (C1 section data on `Body`, C2 duplicates, C3 stanza, C4 placeholder text) drive almost every other task in this module.

## Spec Inputs

**Components and files affected**
- `crates/stesura-core/src/document/model.rs`:
  - `SceneId` becomes `SectionId`.
  - `Block::SceneBreak` becomes `SectionBreak(SectionMark)`.
  - `Body` gains `first_section`.
  - `Mark::Strong` is added.
  - New `Inline::Span` and a verse stanza block.
  - `Inline::Placeholder` gains its reminder text.
  - Relax the `Body::new` duplicate rule for sections.
- `markdown/parse.rs`: section rules (marker only at start or after `***`, bare `***`), stanza block, duplicate demotion.
- `markdown/inline.rs`: delimiter runs for `**` and `***`, the generic span, and the placeholder attribute form. A new `markdown/attributes.rs`.
- `markdown/serialise.rs`: new spellings, with one spelling function per node.
- `markdown/escape.rs`: Pandoc-driven table additions.
- `markdown/canonical.rs`: accept stanza blocks.
- `document/edit.rs`: marks stack, stanza splitting, section break handling.
- `document/offsets.rs`: stanza leaves; marker excluded.
- `document/book.rs` and `document/records.rs`: delete `PlaceholderRecord` and its mutators. `NoteTarget::Section`, `DarlingOrigin` with section and nearby words, ordered records, `SectionRecord` and the loose record. Revisit `check_in_text_ids` scope.
- Tests: `properties.rs`, `performance.rs`, 23 goldens, `tests/` Python contract tests for CI wiring, and the new Pandoc oracle test.

**Patterns to follow**
- Total parser plus identity round trip: typed only when canonical, unknown otherwise.
- One escape table for the parser and the serialiser; one grammar through `canonical_block`.
- Validating constructors that keep an unrepresentable state out (`Paragraph::new`, `Body::new`).
- A new job gets a new module (`attributes.rs`). One spelling function per node, called by serialise, parse and demotion.
- A dedicated Rustdoc `# Errors` section per fallible public item, as the module does today.

**Anti-patterns to avoid**
- A zero-width `Block` for markers (it breaks the join arithmetic).
- Keeping both `Poetry` paragraphs and a stanza block.
- Making `Mark` non-`Copy` to hold attributes.
- Re-typing the same spelling literal in a fourth place.
- Silent Pandoc test skips.
- A hidden helper that selects the typed or unknown fallback (AGENTS.md 2.3).

**Integration constraints**
- Keep the signatures of `parse_body`, `parse_chapter`, `serialise_body`, `serialise_chapter` and `canonical_block`. Callers are in storage, journal, `manuscript.rs` and `editing_session`; the GTK shell has none.
- `document` is `pub(crate)` while `markdown` is `pub`. `parse_body`'s return type is unnameable outside the crate, so decide the export question (S4).
- `is_plain_prose` gates the GUI single-chapter save (`storage.rs:87,280`). A bold or section-break chapter must still be refused there, or the GTK editor adapted.
- Placeholder record removal ripples into `storage.rs` (`read_placeholders`), `text_save.rs`, `journal.rs`, `append.rs`, `metadata_change.rs` and `fault_matrix.rs`. Wave (b) must land in the same compile unit, or those signatures must be adapted in wave (a).
- `toml_edit` is not a dependency yet. Offsets and `Manuscript` semantics must not shift (one U+FFFC per atomic node, one virtual newline between chapters).

**Tech debt that blocks or complicates the rework**
- Duplicated spellings (I4) and duplicated demotion walks (`parse.rs` and `book.rs`).
- Mark-nesting knowledge repeated in `model.rs`, `inline.rs` and `edit.rs`.
- `properties.rs` generators and the non-vacuity `kinds()` list, which must be rewritten with the grammar.
- Stale "spec 5.2.x" doc references.
- No oracle test and no Pandoc in CI (`.github`).

**Test coverage baseline**
- About 160 test functions across this module's files, plus 23 goldens and 12 property tests (law 1, law 2, mutated goldens, token strings, hostile alphabets).
- Retarget the scene, poetry, placeholder, bold-as-unknown and bare-`***`-as-unknown tests listed above.
- New required coverage: Pandoc oracle (AST and visible-text equality) for goldens and generated corpora, duplicate section survival, stanza edits, placeholder text escaping, and attribute-byte stability for the generic span.
- None of this was executed in this review.

**Open questions for the owner or spec author**
1. Canonical nesting order for bold-italic. 2. Whether an empty placeholder reminder is legal. 3. Bare `|` and `| ` stanza line semantics. 4. Whether a generic span may nest another span or mark. 5. Whether the section/loose body ids join the book-wide uniqueness check. 6. How the duplicate-section notice reaches the UI (a `Body` method or a loader report).

**Handoff:** the only files I could name for persistence are the report path above and the memory reflection below, both for the caller to write.

**Proposed lesson for the evolving-agent log (for the caller to persist):** "When assessing a codec rework in Stesura, check whether an ADR-reading reference tool (here Pandoc) sees the escape table's output as prose before approving the grammar. The CommonMark-derived escape table in `markdown/escape.rs` is the likeliest source of silent mismatch with the Pandoc reader."