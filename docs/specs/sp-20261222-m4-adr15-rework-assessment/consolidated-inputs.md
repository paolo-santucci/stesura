# Consolidated assessment — M4 rework to ADR-15

Sources: markdown-document-review.md, storage-review.md, journal-review.md, session-core-review.md, app-and-build-review.md (this directory). Reports were returned inline by the read-only reviewers and persisted by the orchestrator.

## Headline
- ADR-15 item 10 (API breaks: `Library::list` listing, `RecoveryOutcome`, `ExternalChange`, codec `encode/decode` removal) and items 8-9 (one intent shape, keep-both) are already mostly in the code. Do not re-plan them as a rewrite.
- The real gap is: the codec and document model (bold, section markers and first section, stanza block, inline placeholder with text, generic span, Pandoc-driven escaping); sidecar indexes -> one-file-per-item (notes, darlings, sections); `toml_edit` with unknown-key preservation; file kinds in the journal and recovery abort paths; a Pandoc oracle test in CI.

## Cross-module concerns
1. Wave order: `BookFile` (storage) is needed by the journal, and removing `PlaceholderRecord` (document) ripples into storage.rs, text_save.rs, journal.rs, append.rs, metadata_change.rs, fault_matrix.rs. Waves (a) and (b) share a compile unit; wave (a) must either adapt those signatures or land together with (b).
2. Section marker must not be a zero-width `Block` (breaks the join/offset arithmetic); carry it as data on `Body` (first_section) and on the section break.
3. Baseline: per-item files need a directory-level baseline, or items created by sync read as unseen (old design recorded absent index files). Decide per-item failure policy (one damaged item file must not block the book).
4. Undo unit: `Action::Text` holds only a Manuscript (chapters); item files written by an edit are not in history. Decide scope (core-only now, document the limit).
5. `toml_edit` move and removal of strict `deny_unknown_fields` must happen together (ADR item 1). New dependency: Cargo.lock, deny.toml, Flatpak vendoring (`flatpak/prepare.sh` automatic; Flatpak workflow dispatch needs owner authorization).
6. GTK shell: only call-site changes; `src/ui/smoke/failure.rs` hand-writes the journal intent TOML (stage through a core `fixture` helper); `DamageReason`/`RecoveryOutcome`/`Error` changes force catalogs (gettext, Italian) and `tests/golden/smoke-en.txt`.
7. `is_plain_prose` gates the GUI single-chapter save; a bold or section-break chapter must still be refused there.
8. Pandoc: 3.15 is on the dev host and in the container; CI `checks` job has none. The oracle test must not skip silently in CI (counted-test gate needs ignored == 0). Escape table (CommonMark-derived) is unverified against Pandoc: candidates ~x~, ^x^, $x$, fancy list markers, leading % or ---.
9. Fixtures: 25 golden books and 23 chapter goldens encode the first-text grammar; regenerate deliberately and review against Pandoc.
10. Docs updated in the same commits: SPECIFICATION 14.1/14.2, DEVELOPMENT checkpoint, FILE-FORMAT.md, references/pandoc.md.

## Open questions surfaced for the spec (to resolve as [ASSUMED] or at Gate 2)
- Canonical nesting order for bold-italic; empty placeholder reminder legal?; bare `|` stanza line semantics; may a generic span nest another span or mark.
- Do section/loose body ids join the book-wide uniqueness check; how the duplicate-section and unknown-key notices reach the UI (core-only report now).
- Per-item failure policy and directory-level baseline.
- Export of `parse_body` types (document is pub(crate), markdown is pub).

## Per-module Spec Inputs
See the "## Spec Inputs" section at the end of each review file; they are authoritative for file lists, patterns, anti-patterns, integration constraints and test baselines.

## Test baseline
431 stesura-core tests (floor 428, ignored 0), 25 golden books, 23 chapter goldens, 12 property tests; GTK covered by --smoke, Italian smoke, keyboard smoke; Python contract tests. Nothing executed during assessment.
