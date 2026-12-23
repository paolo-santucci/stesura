> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] M4 — Versioned format with lossless round-trip

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 4
```

**Date**: 2026-12-20
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-22
**Spec ref**: `docs/specs/sp-20261220-m4-versioned-format-lossless-roundtrip-spec.md`

---

## 1. Context

This plan implements Milestone 4 of the Stesura 1.0 long plan (FR-06 to FR-10 of the parent spec): a typed document model and Markdown grammar with byte-exact round-trip, format version 2 with sidecars, the journal generalised to one operation shape with fault injection at every step, recovery conflicts that keep both versions, and a library listing that survives damaged books. The 28 SP-spec FRs and 11 NFRs are all covered (28/28 and 11/11). All work happens in the worktree `/home/stesura-dev/stesura-m4` (branch `feature/m4-document-format`); paths below are relative to its root, with `crates/stesura-core/src/` abbreviated in prose as "core". No data migration (D-08), and ADR-15 stays **Proposed** until the owner approves it (MC-03, parent OQ-19); M5 is blocked on that approval.

**How the plan keeps the crate compiling.** The legacy string model, `Intent` and `recover_pending` are touched by about 15 files. Wave 1 pays the tech debt first (journal split, manifest extraction, scaffolding, ADR). New modules are then built additively in disjoint files (waves 2-5), the new engine and loader arrive beside the legacy code (wave 6), builders are added (wave 7), public entry points are switched (wave 8), and the legacy code is removed only after nothing calls it (waves 9-12). Dead-code warnings from the migration are expected in waves 8-9 and cleared by TASK-40, where clippy is first required to be clean.

**Parallel agents share one working tree and one crate.** Rule for every task: the red phase is an assertion failure against a compiling stub (never a compile error in a file another task depends on), run only focused filters (`cargo test --locked -p stesura-core <module>`), and leave the crate compiling when the task ends. If contention appears, the orchestrator may serialise tasks inside a wave without changing the plan.

**Verification on this host.** The host has GTK 4.14 and the application crate needs 4.22, so `cargo test --workspace` and `cargo clippy --workspace` cannot build `src/`. Core tasks are verified locally with `cargo test --locked -p stesura-core`, `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` and `cargo fmt --all -- --check`; the workspace forms of AGENTS.md section 5 run in CI. **Tasks touching `src/` (TASK-11, TASK-29, TASK-43, TASK-44) can only be verified in CI**, and core API changes in waves 3, 8 and 10 (`Library::list`, `recover_pending`, `Conflict`) leave `src/` unbuildable until TASK-43.

**⚠️ Spec gaps** (none blocks decomposition; each is resolved here and recorded in section 6):
- The spec FR table lists **FR-18 twice** (orphan temp files, and a stray `.tmp*` directory or symlink); both are covered by TASK-18 and TASK-38.
- **OQ-01** (raw spans on every node) contradicts the §4 decision **AD-01** (canonical-or-unknown, spans only on unknown nodes). The plan follows §4, which the spec states refines OQ-01.
- Spec §5.1.5 needs split and merge on the typed model but §5.1.1 names no such API. TASK-21 adds `ChapterDocument::split` and `Body::merged`.
- ADR-15 is numbered after ADR-14 of `docs/SPECIFICATION.md`; `DEVELOPMENT.md` has no numbered ADR above ADR-03/05, so TASK-04 re-checks the number.
- The spec has no §6.2 or §6.3, so no Spec Impact input and **no help-update wave** is generated. Canon gaps for library rows are recorded in spec §6.1 and are not resolved by M4.

---

## 2. Dependency Graph

```mermaid
graph TD
    T01["TASK-01"]
    T02["TASK-02"]
    T03["TASK-03"]
    T04["TASK-04"]
    T05["TASK-05"]
    T06["TASK-06"]
    T07["TASK-07"]
    T08["TASK-08"]
    T09["TASK-09"]
    T10["TASK-10"]
    T11["TASK-11"]
    T12["TASK-12"]
    T13["TASK-13"]
    T14["TASK-14"]
    T15["TASK-15"]
    T16["TASK-16"]
    T17["TASK-17"]
    T18["TASK-18"]
    T19["TASK-19"]
    T20["TASK-20"]
    T21["TASK-21"]
    T22["TASK-22"]
    T23["TASK-23"]
    T24["TASK-24"]
    T25["TASK-25"]
    T26["TASK-26"]
    T27["TASK-27"]
    T28["TASK-28"]
    T29["TASK-29"]
    T30["TASK-30"]
    T31["TASK-31"]
    T32["TASK-32"]
    T33["TASK-33"]
    T34["TASK-34"]
    T35["TASK-35"]
    T36["TASK-36"]
    T37["TASK-37"]
    T38["TASK-38"]
    T39["TASK-39"]
    T40["TASK-40"]
    T41["TASK-41"]
    T42["TASK-42"]
    T43["TASK-43"]
    T44["TASK-44"]
    T45["TASK-45"]
    T01 --> T05
    T01 --> T06
    T01 --> T07
    T03 --> T08
    T01 --> T09
    T03 --> T09
    T02 --> T10
    T01 --> T11
    T06 --> T12
    T06 --> T13
    T06 --> T14
    T07 --> T14
    T06 --> T15
    T07 --> T15
    T09 --> T16
    T08 --> T17
    T09 --> T17
    T08 --> T18
    T09 --> T18
    T15 --> T19
    T07 --> T19
    T06 --> T19
    T13 --> T20
    T12 --> T21
    T17 --> T22
    T10 --> T22
    T09 --> T22
    T13 --> T23
    T09 --> T23
    T22 --> T24
    T17 --> T24
    T10 --> T24
    T05 --> T25
    T14 --> T25
    T19 --> T25
    T21 --> T25
    T14 --> T26
    T19 --> T26
    T20 --> T26
    T05 --> T26
    T24 --> T27
    T16 --> T27
    T16 --> T28
    T19 --> T28
    T20 --> T28
    T23 --> T28
    T08 --> T28
    T18 --> T29
    T24 --> T29
    T27 --> T30
    T28 --> T30
    T21 --> T30
    T17 --> T30
    T27 --> T31
    T28 --> T31
    T21 --> T31
    T27 --> T32
    T28 --> T32
    T27 --> T33
    T28 --> T33
    T30 --> T34
    T31 --> T34
    T32 --> T34
    T33 --> T34
    T27 --> T34
    T30 --> T35
    T28 --> T35
    T33 --> T35
    T34 --> T36
    T32 --> T36
    T34 --> T37
    T31 --> T37
    T34 --> T38
    T35 --> T38
    T31 --> T38
    T32 --> T38
    T33 --> T38
    T34 --> T39
    T35 --> T39
    T28 --> T39
    T22 --> T39
    T18 --> T39
    T36 --> T40
    T37 --> T40
    T38 --> T40
    T39 --> T40
    T40 --> T41
    T41 --> T42
    T41 --> T43
    T40 --> T43
    T29 --> T43
    T11 --> T43
    T18 --> T43
    T43 --> T44
    T41 --> T44
    T29 --> T44
    T42 --> T45
    T44 --> T45
    T26 --> T45
    T25 --> T45
    T04 --> T45
```

---

## 3. Execution Waves

### Wave 1 — Tech debt and scaffolding

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-01 | Scaffold new modules and add the new typed error variants | ✓ | — |
| TASK-02 | Split journal.rs: lock, text-save and append modules (tech debt I5) | ✓ | — |
| TASK-03 | Extract manifest types from storage.rs into storage/manifest.rs (tech debt I3) | ✓ | — |
| TASK-04 | Record ADR-15 (format version 2, sidecar layout) in DEVELOPMENT.md as Proposed | ✓ | — |

### Wave 2 — Foundations: model, escape, manifest v2, book files, fault points

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-05 | Seeded test generator, hostile alphabet and exhaustive enumerator | ✓ | TASK-01 |
| TASK-06 | Document model: identifiers, blocks, inlines, validating constructors | ✓ | TASK-01 |
| TASK-07 | Canonical escape table and canonicality check | ✓ | TASK-01 |
| TASK-08 | Manifest format version 2: version probe, typed format and kind | ✓ | TASK-03 |
| TASK-09 | BookFile: typed file names, only path derivation, read-error mapping | ✓ | TASK-01, TASK-03 |
| TASK-10 | Test-only fault points and plan | ✓ | TASK-02 |
| TASK-11 | GUI: English and Italian messages for the new Error variants | ✓ | TASK-01 |

### Wave 3 — Offsets, records, serialiser, inline scanner, baseline, intent record, listing

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-12 | Visible text, OffsetIndex and plain-prose test | ✓ | TASK-06 |
| TASK-13 | Records: placeholder, note and Darling types | ✓ | TASK-06 |
| TASK-14 | Canonical serialiser | ✓ | TASK-06, TASK-07 |
| TASK-15 | Inline scanner: canonical constructs or unknown inlines | ✓ | TASK-06, TASK-07 |
| TASK-16 | Baseline: bytes of every file read, external-change verification | ✓ | TASK-09 |
| TASK-17 | Generalised intent record: OperationKind, FileWrite, TOML v2, stage and clear | ✓ | TASK-08, TASK-09 |
| TASK-18 | Listing that survives damaged books | ✓ | TASK-08, TASK-09 |

### Wave 4 — Block parser, book document, edits, retained copies, sidecars

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-19 | Block parser: total parse_body, parse_chapter and public codec entry points | ✓ | TASK-15, TASK-07, TASK-06 |
| TASK-20 | BookDocument: assembly, identifier uniqueness, duplicate demotion | ✓ | TASK-13 |
| TASK-21 | Edits: replace with protected nodes, normalisation, split and merge helpers | ✓ | TASK-12 |
| TASK-22 | Retained copies: layout, no-clobber writes, enumeration | ✓ | TASK-17, TASK-10, TASK-09 |
| TASK-23 | Sidecar TOML schemas: annotations, notes index, Darlings index | ✓ | TASK-13, TASK-09 |

### Wave 5 — Replay engine, property suite, performance measurement

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-24 | Replay engine: classify, apply idempotently, keep both versions | ✓ | TASK-22, TASK-17, TASK-10 |
| TASK-25 | MC-01 property tests and golden chapter fixtures | ✓ | TASK-05, TASK-14, TASK-19, TASK-21 |
| TASK-26 | Performance and memory measurement on the 150,000-word fixture | ✓ | TASK-14, TASK-19, TASK-20, TASK-05 |

### Wave 6 — Orchestration, loader, GUI messages

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-27 | Journal orchestration on the new engine (additive) | ✓ | TASK-24, TASK-16 |
| TASK-28 | Loader: parse once, BookDocument, sidecars, Baseline, fail-closed legacy prose | ✓ | TASK-16, TASK-19, TASK-20, TASK-23, TASK-08 |
| TASK-29 | GUI: library_text.rs with EN/IT messages for DamageReason and RecoveryOutcome | ✓ | TASK-18, TASK-24 |

### Wave 7 — Operation builders on the generalised journal

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-30 | Builders and validators for text, document and append operations | ✓ | TASK-27, TASK-28, TASK-21, TASK-17 |
| TASK-31 | Builders and validators for split and merge | ✓ | TASK-27, TASK-28, TASK-21 |
| TASK-32 | Delete and restore on the generalised journal, archive at version 2 | ✓ | TASK-27, TASK-28 |
| TASK-33 | Metadata change builders (rename, reorder) on the generalised journal | ✓ | TASK-27, TASK-28 |

### Wave 8 — Switch the public entry points

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-34 | journal.rs: switch save_document, split, merge, save_manuscript and per-kind dispatch | ✓ | TASK-30, TASK-31, TASK-32, TASK-33, TASK-27 |
| TASK-35 | storage.rs: save, save_chapter, append_chapter, title and move on the new engine | ✓ | TASK-30, TASK-28, TASK-33 |

### Wave 9 — Legacy cleanup and MC-02 matrix and integration tests

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-36 | Remove legacy deletion intent code (cleanup) | ✓ | TASK-34, TASK-32 |
| TASK-37 | Remove legacy split/merge intent code (cleanup) | ✓ | TASK-34, TASK-31 |
| TASK-38 | MC-02 fault-injection matrix: every operation at every journal step | ✓ | TASK-34, TASK-35, TASK-31, TASK-32, TASK-33 |
| TASK-39 | Integration tests: golden books, external change, retained copies, listing | ✓ | TASK-34, TASK-35, TASK-28, TASK-22, TASK-18 |

### Wave 10 — Remove the legacy journal

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-40 | Remove the legacy journal; recover_intent becomes recover_pending | — | TASK-36, TASK-37, TASK-38, TASK-39 |

### Wave 11 — Manuscript flip

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-41 | Manuscript over Arc<ChapterDocument>; EditingSession unchanged signatures | — | TASK-40 |

### Wave 12 — Core API cleanup and GUI listing

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-42 | Remove Error::Conflict and the old markdown codec; documentation sweep | ✓ | TASK-41 |
| TASK-43 | GUI: listing with damaged and recoverable rows, typed recovery outcome | ✓ | TASK-41, TASK-40, TASK-29, TASK-11, TASK-18 |

### Wave 13 — GUI smoke flows

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-44 | GUI smoke flows for damaged, recoverable and recovered books | — | TASK-43, TASK-41, TASK-29 |

### Wave 14 — Final verification and checkpoint

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-45 | Final verification, evidence and DEVELOPMENT.md checkpoint | — | TASK-42, TASK-44, TASK-26, TASK-25, TASK-04 |

---

## 4. Tasks

### TASK-01 — Scaffold new modules and add the new typed error variants

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: —
**Spec refs**: NFR-08, NFR-05, NFR-09, FR-20
**Files in scope**: `crates/stesura-core/src/error.rs`, `crates/stesura-core/src/lib.rs`, `crates/stesura-core/src/document.rs`, `crates/stesura-core/src/document/{model,records,book,offsets,edit}.rs`, `crates/stesura-core/src/markdown.rs`, `crates/stesura-core/src/markdown/{escape,inline,parse,serialise}.rs`, `crates/stesura-core/src/markdown/{properties,performance}.rs` (cfg(test) stubs), `crates/stesura-core/src/testing.rs` (cfg(test) stub)
**Agent**: rust-engineer
**Tech context**: Rust module scaffolding, thiserror-style enum

**Description**:
Tech-debt foundation, done first so every later task owns disjoint files. (1) In `error.rs` add, additively, the fieldless variants `ExternalChange`, `ProtectedContent`, `InvalidDocument`, `DuplicateIdentifier`, `InvalidEncoding`, `UnsupportedVersion`, `InvalidSidecar` (spec §5.2.6) with English `Display` text that names no path or parser text. `Conflict` stays until TASK-42 (additive-then-remove keeps the crate compiling). Do not add `#[non_exhaustive]`. (2) Declare the empty modules and create empty stub files with a one-line module Rustdoc: `document` (+ submodules), `markdown::{escape,inline,parse,serialise}`, `#[cfg(test)] markdown::{properties,performance}`, `#[cfg(test)] testing`. `markdown::encode`/`decode` stay untouched. Out of scope: any logic in the stubs; `storage/*` module declarations (owned by TASK-02 and TASK-03).

**Test to write first** (TDD):
```
In `error.rs` tests: `new_variants_are_fieldless_and_path_free` builds each of the 7 new variants, asserts `to_string()` is non-empty and contains none of `/`, `\\`, `.toml`; a helper `fn kind(e: &Error) -> &str` uses an exhaustive `match` with no wildcard arm over every `Error` variant (compile-time guard that a new variant forces a decision). Red: the test does not compile before the variants exist; add the variants with placeholder text first so it fails on the assertion for the empty message, then fill the text.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] `cargo build --locked -p stesura-core --no-default-features` succeeds and `cargo tree -p stesura-core` lists no GTK, GIO or GLib package (NFR-09)
- [ ] `Error` is not `#[non_exhaustive]`; all pre-existing tests unchanged and green

---

### TASK-02 — Split journal.rs: lock, text-save and append modules (tech debt I5)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: —
**Spec refs**: NFR-05, NFR-06
**Files in scope**: `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/{lock,text_save,append}.rs`, `crates/stesura-core/src/storage/journal/{record,replay,retained,fault}.rs` (empty stubs), `crates/stesura-core/src/storage/journal/fault_matrix.rs` (cfg(test) stub)
**Agent**: rust-engineer
**Tech context**: Rust module refactor, journal and file locking

**Description**:
Pure move, no behaviour change. Move `lock_book` into `journal/lock.rs`, the legacy text-save and append intent builders and their tests into `journal/text_save.rs` and `journal/append.rs`, keeping `deletion.rs` and `merge_change.rs` in place. Declare empty stubs for `record`, `replay`, `retained`, `fault` and a `#[cfg(test)] fault_matrix`, so later tasks own disjoint files. The legacy `Intent`, `preflight`, `replay` and `recover_pending` stay in `journal.rs` until TASK-40. Public paths and signatures are unchanged.

**Test to write first** (TDD):
```
Characterisation tests written before the move, in `journal/lock.rs` tests: `lock_is_released_on_drop` (acquire the guard, drop it, acquire again succeeds) and `lock_excludes_second_handle` (while a guard is held, a second `Library` handle in another thread does not obtain the lock; assert whichever of block-then-proceed or refuse the current code exhibits, found by reading `lock_book` first). Both must pass before and after the move. The 19 existing journal tests pass unchanged.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] `wc -l` of `storage/journal.rs` is lower than before and no new file in `storage/` exceeds 800 lines
- [ ] No test deleted or weakened (NFR-06)

---

### TASK-03 — Extract manifest types from storage.rs into storage/manifest.rs (tech debt I3)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: —
**Spec refs**: NFR-05, NFR-06
**Files in scope**: `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/manifest.rs`, `crates/stesura-core/src/storage/{book_file,baseline,sidecar,listing}.rs` (empty stubs), `crates/stesura-core/src/storage/acceptance.rs` (cfg(test) stub)
**Agent**: rust-engineer
**Tech context**: Rust module refactor, TOML manifest validation

**Description**:
Move `Manifest`, `Book`, `Chapter`, `SCHEMA_VERSION` and the manifest validation of `storage.rs` into `storage/manifest.rs`, re-exported with `pub use` so every path (`stesura_core::storage::Manifest`) and every public field stays. Expose one `Manifest::validate(&self) -> Result<()>` holding every rule now spread across `manifest()` and the journal (duplicate chapter IDs, file name must be `manuscript/<id>.md`, non-empty chapter list). `Library::list` stays in `storage.rs` until TASK-18. Declare empty stubs for `book_file`, `baseline`, `sidecar`, `listing` and a `#[cfg(test)] acceptance`.

**Test to write first** (TDD):
```
`manifest.rs` tests: `validate_rejects_duplicate_chapter_ids`, `validate_rejects_file_not_derived_from_id` (file `manuscript/other.md` for id X), `validate_rejects_empty_chapter_list`, each expecting `Error::InvalidBook`; `validate_accepts_created_book` on a manifest from `Library::create`. `load_and_validate_agree`: the same invalid manifest bytes written to disk make `Library::load` return the same variant as `Manifest::validate`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Existing 15 `storage.rs` tests pass unchanged
- [ ] `storage.rs` shrinks; no new file exceeds 800 lines

---

### TASK-04 — Record ADR-15 (format version 2, sidecar layout) in DEVELOPMENT.md as Proposed

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-12
**Files in scope**: `DEVELOPMENT.md`
**Agent**: rust-engineer
**Tech context**: Architecture decision record, Markdown

**Description**:
Append the ADR-15 text of spec §5.4 verbatim to `DEVELOPMENT.md` with `Status: Proposed (2026-12-20). Approval: owner, pending. M5 does not start before approval.` ADR-14 is the last number in `docs/SPECIFICATION.md` and `DEVELOPMENT.md` has no numbered ADR beyond ADR-03/05, so ADR-15 is free; re-check before writing. The ADR links to the spec for tables instead of copying them. Do not mark it Approved; owner approval is a gate for M5 (MC-03, OQ-19) and is reported at close.

**Test to write first** (TDD):
```
Shell check written first and run red: `grep -c "^## ADR-15" DEVELOPMENT.md` must print 1; `grep -c "Status: Proposed" DEVELOPMENT.md` must be at least 1 for the ADR block; the ADR block contains the eight numbered decisions (`grep -c "^[1-8]\. "` within the block equals 8). All three fail (0) before the edit and pass after.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] ADR status reads Proposed and names the owner approval as pending
- [ ] No other section of `DEVELOPMENT.md` is modified

---

### TASK-05 — Seeded test generator, hostile alphabet and exhaustive enumerator

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-05, FR-06, NFR-02, NFR-07
**Files in scope**: `crates/stesura-core/src/testing.rs`
**Agent**: rust-engineer
**Tech context**: Rust test infrastructure, xorshift PRNG (no new crate)

**Description**:
`#[cfg(test)]` module: xorshift64 generator with a fixed-seed constructor (zero seed mapped to a non-zero state), a hostile alphabet of at least 20 characters (including `\r`, NUL, U+FFFC, a combining mark, an emoji, tab, `\`, `*`, `_`, `[`, `]`, `~`, `&`, `|`, `#`), a function producing random strings of bounded length from it, scalar-level mutation helpers (insert, delete, swap) and an exhaustive enumerator of all strings of length 0..=4. No dependency is added (NFR-07).

**Test to write first** (TDD):
```
`same_seed_same_first_1000_values`; `zero_seed_does_not_stick` (1000 draws are not all equal); `alphabet_has_at_least_20_distinct_chars_and_required_members`; `enumerator_yields_sum_n_pow_k_strings_without_duplicates` for a 3-character alphabet (1+3+9+27+81 = 121) and for the real alphabet (count equals the closed formula, checked with a `HashSet`).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] `git diff Cargo.lock` is empty (0 packages added)

---

### TASK-06 — Document model: identifiers, blocks, inlines, validating constructors

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-01, FR-02, FR-04, FR-05, FR-07, NFR-10
**Files in scope**: `crates/stesura-core/src/document/model.rs`, `crates/stesura-core/src/document.rs`
**Agent**: rust-engineer
**Tech context**: Rust domain model, invariant-enforcing constructors

**Description**:
Implement spec §5.1.1: `SceneId`, `AnchorId`, `PlaceholderId`, `NoteId`, `DarlingId` (Copy, Eq, Ord, Hash; `new`, `from_uuid`, `uuid`), `LineEnding`, `ParagraphStyle`, `Mark`, `Inline`, `Block`, `UnknownInline` and `UnknownBlock` (raw text, `pub(crate)` constructors so only the parser builds them), `Paragraph::new`, `Body::new`, `ChapterDocument::{new,id,title,body}`. `Body::visible_text`, `offsets` and `is_plain_prose` are TASK-12. Rustdoc on every public item with `# Errors`, and the offset semantics of §5.2.4 documented in `document.rs`. Out of scope: records, book, edit, parsing.

**Test to write first** (TDD):
```
`Paragraph::new` table: `Text("a\nb")`, `Text("\r")`, `Text("\0")`, `Text("\u{FFFC}")` -> `UnsupportedText`; empty `Text`, two adjacent `Text`, empty `Marked`, `Marked(Emphasis,[Text(" a")])`, `Marked(Emphasis,[Marked(Emphasis,..)])`, two adjacent `Marked(Strike)` -> `InvalidDocument`; each valid style accepted. `Body::new(vec![],_)` -> `InvalidDocument`; `Body::new([empty body paragraph], Newline)` -> `InvalidDocument`; a repeated `SceneId`/`AnchorId`/`PlaceholderId` -> `DuplicateIdentifier`, while the same UUID used as a `SceneId` and an `AnchorId` is accepted. Identifiers: 1,000 `new()` values distinct; `from_uuid(x).uuid()==x`; usable in `BTreeSet` and `HashSet`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Every constructor error leaves no value (nothing partially built)
- [ ] `cargo doc --no-deps -p stesura-core` reports 0 warnings for `document`

---

### TASK-07 — Canonical escape table and canonicality check

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-05, FR-06
**Files in scope**: `crates/stesura-core/src/markdown/escape.rs`
**Agent**: rust-engineer
**Tech context**: Markdown escaping, single source of truth for parser and serialiser

**Description**:
Implement the single escape table of spec §5.2.3: `escape_text(&str, position) -> String` for the serialiser and `is_canonical_escape(...)` for the parser, both driven by one table so they cannot drift. Always escaped: `\ * _ [ ] <` and backtick. `~`/`+` only next to the same character. `&` only before an ASCII letter or `#`. First character of paragraph content: `# > - + = | :`; digits followed by `.` or `)` escape the `.`/`)`. Leading and trailing space of a paragraph become `&#32;`, a tab anywhere `&#9;`. Reserved characters (`\n`, `\r`, NUL, U+FFFC) are not escapable here. Any character the table does not list is never escaped.

**Test to write first** (TDD):
```
One assertion per table row of spec §5.2.3, for example: `a~b` stays `a~b` while `a~~b` escapes the tildes; `AT&T` escapes the `&` while `a & b` is unchanged; `# x` at paragraph start escapes the `#`; `1. x` escapes only the `.`; ` x ` becomes `&#32;x&#32;`; `a<tab>b` becomes `a&#9;b`; `a.b!"` is unchanged (unlisted characters are never escaped). Canonicality: a fixed table of 30+ spellings in which `\.`, `&#32;` between words, `&amp;`, `\a`, `&#x20;` and `&#09;` are non-canonical and every output of `escape` is canonical.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] The parser-facing function and the serialiser-facing function read the same table constant (asserted by a test that mutates nothing but iterates the table)

---

### TASK-08 — Manifest format version 2: version probe, typed format and kind

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-03
**Spec refs**: FR-11, NFR-06, NFR-08
**Files in scope**: `crates/stesura-core/src/storage/manifest.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/deletion.rs`, `crates/stesura-core/src/storage/journal/merge_change.rs`, `crates/stesura-core/src/editing_session.rs`
**Agent**: rust-engineer
**Tech context**: serde TOML versioning, enum-typed manifest fields

**Description**:
Set the manifest `schema_version` to 2 (D-08: no migration). Add the version probe that reads `schema_version` as an integer before strict parsing: integer other than 2 -> `UnsupportedVersion` even with unknown fields; missing, negative, string or float -> `InvalidBook`; version 2 with unknown fields -> `InvalidBook`. Replace the `String` fields by `BookFormat` (`"novel"`) and `ChapterKind` (`"chapter"`) enums (serde renamed, `deny_unknown_fields` kept). Compile-only call-site edits in `journal.rs`, `deletion.rs`, `merge_change.rs`, `editing_session.rs` and tests; legacy journal intent version behaviour is unchanged. Existing v1 golden fixtures are rewritten to version 2 or to assert `UnsupportedVersion`, never deleted (NFR-06); list every contract change in the task notes.

**Test to write first** (TDD):
```
`probe_version_1_and_3_with_unknown_fields_is_unsupported`, `probe_version_2_with_unknown_field_is_invalid_book`, `probe_missing_negative_string_float_is_invalid_book`; `created_book_has_schema_version_2`; `load_refuses_version_1_without_modifying_files` (directory snapshot equal before and after); `BookFormat`/`ChapterKind` reject any value but `novel`/`chapter`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Every changed pre-M4 test is listed with its stronger or equal replacement assertion
- [ ] Parallel tasks in this wave do not touch these files

---

### TASK-09 — BookFile: typed file names, only path derivation, read-error mapping

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-01, TASK-03
**Spec refs**: FR-14, FR-11, NFR-08
**Files in scope**: `crates/stesura-core/src/storage/book_file.rs`
**Agent**: rust-engineer
**Tech context**: Rust path safety, symlink-aware file reads

**Description**:
Implement `BookFile` (spec §5.1.5: `Manifest`, `Chapter(Uuid)`, `DeletedChapter(Uuid)`, `Annotations`, `NotesIndex`, `Note(NoteId)`, `DarlingsIndex`, `Darling(DarlingId)`) with `pub(crate) fn relative_path(&self) -> PathBuf` built only from the fixed literals of §5.2.1 and `Uuid::hyphenated`, no constructor from a string, plus serde tagging (`kind = "chapter", id = ...`) for the intent. Implement the regular-file read of §5.1.6 in this one place: absent, symlink or directory, non-UTF-8, version, with the mapping table for the manifest-in-load, manifest-in-list, chapter and sidecar columns.

**Test to write first** (TDD):
```
Table test: each variant -> exact path (`BookFile::Chapter(id)` -> `manuscript/<id>.md`, `Note(id)` -> `notes/<id>.md`, etc.). For 1,000 random UUIDs no path contains `..`, a leading `/`, NUL or a component other than a fixed literal or the hyphenated lowercase UUID. Read mapping: on a temp library one case per cell of the §5.1.6 table (absent chapter -> `Io(NotFound)`, symlinked chapter -> `InvalidBook`, symlinked sidecar -> `InvalidSidecar`, non-UTF-8 chapter -> `InvalidEncoding`), each with an error text free of paths.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] `BookFile` has no public constructor taking a string or path

---

### TASK-10 — Test-only fault points and plan

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-02
**Spec refs**: FR-16
**Files in scope**: `crates/stesura-core/src/storage/journal/fault.rs`
**Agent**: rust-engineer
**Tech context**: Rust cfg(test) thread-local fault injection

**Description**:
Implement spec §5.1.7: `pub(crate) enum FaultPoint { IntentStaged, WriteStaged(usize), WritePublished(usize), ManifestStaged, ManifestPublished, RetainedWritten(usize), RetainedRecorded, IntentCleared }` and `pub(crate) fn reach(point) -> io::Result<()>`. Under `cfg(test)`: a thread-local plan, `fail_at(k)`, `points()` and automatic reset after the failing run; the k-th `reach` returns `Err(io::Error::other("injected"))` after that point's effect. Outside tests `reach` is an empty `Ok(())`, the plan does not exist and nothing is `pub`.

**Test to write first** (TDD):
```
`fail_at_k_fails_exactly_the_kth_reach` (run 5 reaches with `fail_at(3)`: Ok, Ok, Err, then plan reset so the 4th call is Ok); `points_counts_reaches_of_last_run`; `unarmed_reach_always_ok`; `plan_is_thread_local` (arming in the test thread leaves a spawned thread unaffected); `release_build_has_no_fail_at` checked by compiling the module under `cfg(not(test))` in a doc-free assertion: `cargo build --locked -p stesura-core --release` succeeds and `cargo doc --no-deps -p stesura-core` lists no item from `fault`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Every future call site must read `fault::reach(FaultPoint::...)?;` visibly (AGENTS.md §2.3); documented in module Rustdoc

---

### TASK-11 — GUI: English and Italian messages for the new Error variants

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-27, NFR-08, NFR-11
**Files in scope**: `src/ui/error_text.rs`
**Agent**: gnome-app-developer
**Tech context**: GTK 4 application string tables, tr() EN/IT pairs

**Description**:
Add exhaustive-match arms (no wildcard) for `ExternalChange`, `ProtectedContent`, `InvalidDocument`, `DuplicateIdentifier`, `InvalidEncoding`, `UnsupportedVersion`, `InvalidSidecar`, each with a `tr()` English and Italian pair that names the cause and the safe state ("Nothing was changed."), without paths or `.toml`. The `Conflict` arm stays until TASK-43. This task only touches `src/`: the GUI crate cannot be built on the host (GTK 4.14), so it is verified in CI only.

**Test to write first** (TDD):
```
In the existing `error_text.rs` test module: for each new variant the English and Italian strings are non-empty, differ from each other, and contain none of `/`, `\`, `.toml`; the match has no wildcard arm so a missing variant fails the build. Authored locally; executed only by CI (`cargo test --locked --workspace`).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions: verified by the CI workspace run (this task cannot be built on the host)
- [ ] Not buildable on the host: record in the report that CI is the only verification (AGENTS.md §6)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (here: §8 accessibility; library-row states have no canon IDs, see the CANON GAP in spec §6.1); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-12 — Visible text, OffsetIndex and plain-prose test

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-06
**Spec refs**: FR-10, NFR-03
**Files in scope**: `crates/stesura-core/src/document/offsets.rs`
**Agent**: rust-engineer
**Tech context**: Rust prefix-sum index over a tree, Unicode scalar offsets

**Description**:
Implement `Body::visible_text`, `Body::offsets`, `Body::is_plain_prose`, `OffsetIndex::{len,locate,offset_of}` and `Locus` per §5.1.1 and §5.2.4: blocks joined by one `\n`; `Marked` adds nothing; placeholder, anchor, scene break and unknown block add one U+FFFC; an unknown inline adds its raw text; title and `LineEnding` add nothing. Prefix sums per block give `O(log n)` lookup. Tie-break pinned: at the boundary between two leaves `locate` returns the earlier leaf's end; the `\n` after a block belongs to that block.

**Test to write first** (TDD):
```
Fixture with emphasis, anchor, placeholder, scene break, unknown inline and unknown block: `locate(o)` then `offset_of` returns `o` for every `o` in `0..=len`; `len == visible_text().chars().count()`; `locate(len+1)` -> `InvalidLocation`; an `offset_of` locus naming a missing leaf, a block past the end, or `inner` past the leaf -> `InvalidLocation`; boundary tie-break cases pinned; `is_plain_prose` true only for body paragraphs of unmarked text; for plain prose `visible_text` equals the old decoded prose on the 6 existing manuscript projection fixtures.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-13 — Records: placeholder, note and Darling types

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-06
**Spec refs**: FR-03, FR-04
**Files in scope**: `crates/stesura-core/src/document/records.rs`
**Agent**: rust-engineer
**Tech context**: Rust domain records

**Description**:
Implement `PlaceholderRecord::new` (refuses `\r` and NUL with `UnsupportedText`, keeps tabs and Unicode), `NoteTarget {Book, Chapter(Uuid), Anchor(AnchorId)}`, `Note`, `DarlingOrigin`, `Darling` per §5.1.2. Records need not match the text (M7 reconciles).

**Test to write first** (TDD):
```
`placeholder_accepts_tab_and_unicode`, `placeholder_refuses_cr_and_nul` (`UnsupportedText`); `note_and_darling_bodies_are_body_values`; `note_target_covers_book_chapter_anchor`; a record whose id is absent from any text is accepted unchanged.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-14 — Canonical serialiser

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-06, TASK-07
**Spec refs**: FR-05, FR-01, FR-02, FR-06
**Files in scope**: `crates/stesura-core/src/markdown/serialise.rs`
**Agent**: rust-engineer
**Tech context**: Markdown serialisation, Pandoc attribute syntax

**Description**:
Implement `serialise_body(&Body) -> String` and `serialise_chapter(&ChapterDocument) -> String` (title not serialised): blocks joined by `\n\n`, one final `\n` only for `LineEnding::Newline`; emphasis `*x*`, underline `[x]{.underline}`, strike `~~x~~`, placeholder `[]{#p-<uuid>}`, anchor `[]{#a-<uuid>}`, scene break `*** {#s-<uuid>}`, poetry `| text`, flush `[text]{.flush}`; unknown nodes emit their raw bytes; text runs use `escape.rs`. Infallible for any valid model. The `markdown.rs` re-export lines are owned by TASK-19.

**Test to write first** (TDD):
```
Golden strings: a hand-built `Body` of each node kind serialises to the exact expected string (blank-line separation, final newline only for `Newline`, lowercase hyphenated UUIDs); an unknown block and unknown inline re-emit their raw bytes unchanged; `serialise_chapter` ignores the title (two chapters differing only by title give equal bytes).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Module is reachable by `markdown::serialise::serialise_body` until TASK-19 re-exports it

---

### TASK-15 — Inline scanner: canonical constructs or unknown inlines

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-06, TASK-07
**Spec refs**: FR-02, FR-06, FR-07
**Files in scope**: `crates/stesura-core/src/markdown/inline.rs`
**Agent**: rust-engineer
**Tech context**: Hand-written total scanner, Markdown inline grammar

**Description**:
Implement `pub(super) fn parse_inline(text: &str) -> Vec<Inline>` for spec §5.2.2: canonical emphasis, underline, strike, placeholder, anchor become typed nodes (nesting preserved); every other byte run becomes `UnknownInline` holding the exact raw bytes; recognised foreign constructs (link, image, footnote reference, code span, autolink, inline HTML, strong) are taken whole as one unknown inline; otherwise the single non-canonical character is the unknown inline; adjacent unknown runs merge. UUIDs are typed only in lowercase hyphenated form. Total: never fails or panics on any `&str`. Reserved characters (`\r`, NUL, U+FFFC) are always inside unknown inlines.

**Test to write first** (TDD):
```
`*a*`, `[a]{.underline}`, `~~a~~`, `[]{#p-<uuid>}`, `[]{#a-<uuid>}` and `*[a]{.underline}*` give the expected typed trees. Each of unbalanced `*a`, overlapping `*a [b* c]{.underline}`, `* a*`, `**`, `_x_`, `**x**`, `[t](u)`, `![t](u)`, `[^x]`, a code span, an autolink, inline HTML, an uppercase-UUID anchor, a 35-character id gives exactly one unknown inline holding the raw bytes and no typed node. Concatenating the serialisation of the result (using the serialise module from TASK-14 in a test only if present, otherwise a local raw-concatenation helper in the test) reproduces the input for 200 table inputs.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-16 — Baseline: bytes of every file read, external-change verification

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-09
**Spec refs**: FR-19, FR-20, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/baseline.rs`
**Agent**: rust-engineer
**Tech context**: Rust file-state snapshot and comparison

**Description**:
Implement `Baseline` recording, per `BookFile`, the bytes read or its absence (spec §5.1.5, §5.2.1) and `verify(&self, dir) -> Result<()>` returning `Error::ExternalChange` for any difference, including a sidecar created or deleted since load. `verify` is read-only. It replaces `OpenedBook.markdown` as the conflict baseline in TASK-28.

**Test to write first** (TDD):
```
On a temp book: `verify` Ok when unchanged and when an absent sidecar stays absent; `ExternalChange` after an external edit of a chapter, of the manifest, of a sidecar read at load, after creating an absent sidecar, after deleting a sidecar and a chapter; directory snapshot (names and hashes) identical before and after `verify`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Never returns `Error::Conflict`

---

### TASK-17 — Generalised intent record: OperationKind, FileWrite, TOML v2, stage and clear

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-08, TASK-09
**Spec refs**: FR-13, FR-11, FR-14, NFR-08
**Files in scope**: `crates/stesura-core/src/storage/journal/record.rs`
**Agent**: rust-engineer
**Tech context**: Rust serde TOML, durable no-clobber file staging

**Description**:
Define the new `Intent { schema_version = 2, id: Uuid, operation: OperationKind, writes: Vec<FileWrite> }`, `OperationKind` (`text`, `document`, `append`, `split`, `merge`, `delete`, `restore`, `metadata`) and `FileWrite { file: BookFile, before: Option<String>, after: Option<String> }` (spec §5.2.5). Provide read (regular-file check, version probe before strict parsing), stage (no-clobber, fsync file and directory) and clear (remove, fsync). Structural validation, each failure `CorruptJournal`: two writes to one `BookFile`, `before == after`, a manifest write not last, an after-manifest failing `Manifest::validate`, a write that removes a `Chapter` file. Intent `schema_version` other than 2 -> `UnsupportedVersion`. Per-kind validators are added by TASK-30..TASK-32. The old `Intent` in `journal.rs` stays untouched; the new type lives only in `record.rs`.

**Test to write first** (TDD):
```
Round-trip of a 3-write intent; `stage_twice_is_refused_and_first_is_intact`; `clear_removes_and_directory_has_no_intent`; one test per structural rule above expecting `CorruptJournal`; intent with `schema_version = 3` containing unknown fields -> `UnsupportedVersion`; intent path that is a symlink or directory -> `CorruptJournal`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-18 — Listing that survives damaged books

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-08, TASK-09
**Spec refs**: FR-24, FR-25, FR-26, FR-18, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/listing.rs`, `crates/stesura-core/src/storage.rs`
**Agent**: rust-engineer
**Tech context**: Rust directory classification, per-book fault isolation

**Description**:
Implement `LibraryListing`, `ListedBook`, `BookState {Openable, RecoveryPending}`, `DamagedBook`, `DamageReason {UnreadableManifest, InvalidManifest, UnsupportedVersion, UntrustedJournal}` and `Library::list() -> Result<LibraryListing>` per §5.1.5. Every UUID-named directory under `books/` is classified independently, reading only the manifest and the intent metadata; directories not named by a UUID (including `.tmp*`) are ignored; stray `.tmp*` entries inside a book are never read. Books sort by lowercase title then id, damaged by id. No lock, no write. Only a failure of `books/` itself fails the call. Remove `list` and its all-or-nothing tests from `storage.rs`; the tests near lines 590 and 627 are rewritten (not deleted) to assert the new contract. The application (`src/ui.rs`) breaks until TASK-43; core is verified with `-p stesura-core`.

**Test to write first** (TDD):
```
One case per `DamageReason` (missing manifest, manifest as directory/symlink/non-UTF-8 -> `UnreadableManifest`; bad TOML or failing `validate` at v2 -> `InvalidManifest`; v1 and v3 -> `UnsupportedVersion`; intent as directory or symlink -> `UntrustedJournal`); healthy book with a regular intent -> `RecoveryPending`; a library with one valid and two damaged books returns the valid one in `books` and both in `damaged` and succeeds (rewrites the old "list fails on a bad book" tests); a stray `.tmp*` directory and symlink inside a book and a UUID-less directory under `books/` never change the result; `books/` missing -> `InvalidBook` or `Io`; empty library -> two empty vectors; listing creates no `.write-lock` and modifies no file (snapshot compare).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Every old assertion that `list` fails is replaced by a stronger assertion on the new result (NFR-06)

---

### TASK-19 — Block parser: total parse_body, parse_chapter and public codec entry points

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-15, TASK-07, TASK-06
**Spec refs**: FR-01, FR-06, FR-07, FR-10
**Files in scope**: `crates/stesura-core/src/markdown/parse.rs`, `crates/stesura-core/src/markdown.rs`
**Agent**: rust-engineer
**Tech context**: Total block classifier, canonical-or-unknown parsing

**Description**:
Implement `parse_body` and `parse_chapter` per §5.2.2: split on `\n\n`, strip one final `\n` into `LineEnding::Newline` (only when not part of a separator), classify each segment in rule order 1-6 (multi-line -> unknown block; `*** {#s-<uuid>}` -> scene break; unmodelled CommonMark starts -> unknown block; `| ` poetry; `[...]{.flush}` flush; else body), delegate inline content to `inline::parse_inline`. Re-export `parse_body`, `parse_chapter`, `serialise_body`, `serialise_chapter` from `markdown.rs`; `encode`/`decode` remain until TASK-42 and the legacy `unsupported_source_is_rejected` test stays until TASK-35. Total over valid UTF-8.

**Test to write first** (TDD):
```
One case per rule 1-6 and per rule-3 start (`#`, `>`, `-`, `+`, `* `, `1.`, `1)`, `---`, `___`, `***`, `* * *`, backtick fence, `~~~`, four spaces, `<`, `[l]:`, `[^l]:`, `:::`); precedence (multi-line segment starting `*** {#s-..}` is one unknown block); `|verse` is not poetry; `[a]{.flush} tail` is a body paragraph; EC-01/02: `""`, `"a\n"`, `"a\n\n"`, `"a\n\n\n"` give the specified trees; CRLF source is one unknown block; NUL and U+FFFC never appear in a typed `Text`; for every case `serialise_body(&parse_body(s)) == s`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] `parse_body` never panics (checked by TASK-25)

---

### TASK-20 — BookDocument: assembly, identifier uniqueness, duplicate demotion

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-13
**Spec refs**: FR-03, FR-04
**Files in scope**: `crates/stesura-core/src/document/book.rs`
**Agent**: rust-engineer
**Tech context**: Rust Arc-shared document, copy-on-write chapters

**Description**:
Implement `BookDocument::{new,chapters,chapter_mut (Arc::make_mut),placeholders,notes,darlings,set_*}` and `pub(crate) assemble(...)` per §5.1.2: uniqueness of in-text and record identifiers across chapters, note bodies and Darling bodies; on load the first occurrence in reading order (chapters in manifest order, then note bodies, then Darling bodies in index order) stays typed and later ones are demoted to unknown nodes with identical bytes; duplicate record IDs in a sidecar are `InvalidSidecar`. Chapters are `Vec<Arc<ChapterDocument>>`.

**Test to write first** (TDD):
```
`new` -> `InvalidBook` for no chapter and a repeated chapter id; `DuplicateIdentifier` for an in-text id repeated across two chapters, chapter and note, note and Darling, and a repeated `NoteId`/`DarlingId`; `set_*` returns `DuplicateIdentifier` and leaves the document unchanged; `assemble` demotes duplicates and the serialised book equals the original bytes; `chapter_mut` leaves every other chapter `Arc::ptr_eq`; unknown id returns `None`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-21 — Edits: replace with protected nodes, normalisation, split and merge helpers

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-12
**Spec refs**: FR-08, FR-10, FR-15, FR-05
**Files in scope**: `crates/stesura-core/src/document/edit.rs`
**Agent**: rust-engineer
**Tech context**: Rust tree editing with invariant preservation

**Description**:
Implement `ChapterDocument::replace(range, replacement) -> Result<usize>` per §5.1.1 and EC-11..EC-15, EC-19: `\n` splits a paragraph and the new one keeps its style; inserted text takes the marks of the preceding typed character; ranges partly inside an unknown node, covering an unknown node whole, or covering only the separator next to an atomic block give `ProtectedContent`; covering an atomic node whole removes it; the result is normalised (marks trimmed to non-space content, empty marks removed, adjacent equal marks merged) before validation; nothing changes on error. Plan addition (spec §5.1.5 needs it, §5.1.1 does not name it): `ChapterDocument::split(offset) -> Result<(Body, Body)>` and `Body::merged(left, right) -> Body` (merged takes the right `LineEnding`, EC-18), refusing a split inside an unknown inline or on an atomic block with `ProtectedContent`. Logged in section 6.

**Test to write first** (TDD):
```
insert/delete/replace inside a paragraph; `\n` split keeps style; marks inherited; tab stored as `&#9;`-serialised text; reversed range and past-end -> `InvalidLocation`; replacement with `\r`, NUL, U+FFFC -> `UnsupportedText`; boundary insertion next to an unknown inline succeeds and does not extend it; a range ending inside an unknown inline, covering one whole, or covering only the separator after a scene break -> `ProtectedContent`; covering the U+FFFC of a scene break removes exactly it; normalisation cases (interior deleted down to spaces, whole text deleted, two same marks merged); Unicode ranges over combining marks and ZWJ emoji are scalar-wise; after every refusal the chapter `==` its previous value. `split` at 0 and at the end gives an empty half; `merged` takes the right ending and visible text is conserved.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-22 — Retained copies: layout, no-clobber writes, enumeration

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-17, TASK-10, TASK-09
**Spec refs**: FR-21, FR-23, FR-18, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/journal/retained.rs`
**Agent**: rust-engineer
**Tech context**: Rust durable file copies, conflict preservation

**Description**:
Implement `conflicts/<intent-uuid>/<mirrored BookFile path>` writing (no-clobber, fsync, an identical existing copy is reused, a different one -> `ExternalChange`), `record.toml` (`schema_version = 2`, intent, operation, `[[copies]] file, reason`) written after all copies, `retained_copies(id)` ordered by intent id then write order and skipping a directory without a record, `read_retained`, `RetainedCopy`, `RetentionReason {Diverged, NotApplied, Applied}`, with `fault::reach(RetainedWritten(j))?` after each copy and `RetainedRecorded` after the record. A `conflicts` directory that is a symlink is refused. No function deletes, moves or rewrites a retained copy.

**Test to write first** (TDD):
```
Copy path mirrors the `BookFile` path; second write of identical bytes reused; different bytes -> `ExternalChange` and untouched; record written last (inject `RetainedWritten(0)` failure: no `record.toml`, copy present, rerun finishes); `retained_copies` order, skipped half-written directory, malformed record -> `InvalidSidecar`, record version 3 -> `UnsupportedVersion`; `read_retained` exact bytes, unknown copy -> `InvalidLocation`, non-UTF-8 -> `InvalidEncoding`. Source-scan test: no `remove_file`, `remove_dir` or `rename` in `storage/` references a retained path.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-23 — Sidecar TOML schemas: annotations, notes index, Darlings index

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-13, TASK-09
**Spec refs**: FR-03, FR-11, FR-14, NFR-08
**Files in scope**: `crates/stesura-core/src/storage/sidecar.rs`
**Agent**: rust-engineer
**Tech context**: serde TOML sidecars with version probe

**Description**:
Implement the three schemas of §5.2.5 (`annotations.toml` placeholders; `notes/index.toml` with `target` as `book`/`chapter`/`anchor`; `darlings/index.toml` with optional origin) mapping to the records of TASK-13, version probe before strict parsing (version other than 2 -> `UnsupportedVersion`), duplicate record id, non-UUID, bad `target.kind`, zero-byte or symlinked file -> `InvalidSidecar`. Bodies of notes and Darlings are plain Markdown read by the loader (TASK-28); a body file the index does not list is never read. Zero records is valid.

**Test to write first** (TDD):
```
Each schema round-trips records; version 3 with unknown fields -> `UnsupportedVersion`; one case each for malformed UUID, duplicate id, `target.kind = "x"`, symlinked index, zero-byte index -> `InvalidSidecar`; empty list valid; errors carry no path text.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-24 — Replay engine: classify, apply idempotently, keep both versions

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-22, TASK-17, TASK-10
**Spec refs**: FR-13, FR-16, FR-17, FR-21, FR-22, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/journal/replay.rs`
**Agent**: rust-engineer
**Tech context**: Roll-forward journal replay, idempotency, conflict retention

**Description**:
Implement AD-05/AD-06: `classify(write, disk) -> Applied | Pending | Diverged` (disk equals `after` applied; equals `before` pending; absent with `before` present pending, EC-30; anything else diverged; non-regular destination -> `InvalidBook`), classification performs no write. `apply(intent)`: no divergence -> apply pending writes in order, manifest last, temp file beside the destination, re-check `before`, rename, sync directory, with `fault::reach` after each step (`WriteStaged(i)`, `WritePublished(i)`, `ManifestStaged`, `ManifestPublished`); any divergence -> apply nothing, retain the `after` of every write via `retained`, return the retained count. Define `pub enum RecoveryOutcome {NothingPending, Replayed, KeptBoth{retained: usize}}` here (re-exported by `journal.rs` in TASK-27). Per-kind validators are not called here (dispatch is TASK-34).

**Test to write first** (TDD):
```
Synthetic 3-write intent (two chapters + manifest): disk equal to `before` -> `Replayed`, final bytes equal `after`; replaying 3 times gives identical bytes; disk already equal `after` -> `Replayed` with no write; EC-30 deleted destination -> `Replayed`; diverged chapter while manifest pending (EC-31) -> `KeptBoth{retained:3}`, on-disk files unchanged, three copies equal the `after` bytes; destination is a directory -> `InvalidBook`; fault at every `reach` index (loop over `fail_at(k)`) then a clean rerun converges to the same final state as an uninterrupted run.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Declared reach count equals `1 + 2n + 2 + 1` for n chapter writes plus manifest (spec §5.1.7)

---

### TASK-25 — MC-01 property tests and golden chapter fixtures

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-05, TASK-14, TASK-19, TASK-21
**Spec refs**: FR-05, FR-06, FR-07, FR-08, NFR-02, NFR-06
**Files in scope**: `crates/stesura-core/src/markdown/properties.rs`, `crates/stesura-core/tests/golden/chapters/**`
**Agent**: test-writer-fixer
**Tech context**: Property testing with an in-tree seeded generator

**Description**:
Write the MC-01 suite with the generator of TASK-05 (no crate): law 1 `parse_body(serialise_body(b)) == b` for at least 10,000 generated valid bodies (every block kind, mark, nesting, placeholder, anchor, unknown nodes obtained by parsing hostile text), with a non-vacuity check that every node kind occurred; law 2 `serialise_body(parse_body(s)) == s` for at least 10,000 random hostile strings, mutated goldens, and the exhaustive enumeration of all strings of length 0..=4 over the 20+ hostile characters; text-preservation enumeration (each short string as text of body, emphasis, underline, strike, poetry, flush: refused with a typed error or visible text preserved); edit closure for 10,000 `(document, range, replacement)` triples (typed error with the chapter unchanged, or a result that round-trips with the expected visible text). Add golden chapter files (one per modelled element and one per preserved foreign syntax: heading, list, table, link, image, footnote, LitRPG fence, screenplay, CRLF, hand-wrapped paragraph, uppercase-UUID anchor) read by `include_str!`. The legacy `unsupported_source_is_rejected` test is rewritten by TASK-35, not here.

**Test to write first** (TDD):
```
The suite itself is the test. Authored against the parser and serialiser of the earlier tasks; if a law fails, record the failing seed and report a defect to the owning task (this task edits tests and fixtures only). Elapsed time is recorded; the 60 s budget (NFR-02) is asserted only under `--release`, debug records it.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Fixed seed constant documented; at least 1 golden per modelled element and per foreign syntax
- [ ] Whole suite under 60 s with `cargo test --locked -p stesura-core --release markdown::properties`

---

### TASK-26 — Performance and memory measurement on the 150,000-word fixture

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-14, TASK-19, TASK-20, TASK-05
**Spec refs**: NFR-03, NFR-04
**Files in scope**: `crates/stesura-core/src/markdown/performance.rs`
**Agent**: rust-engineer
**Tech context**: Rust benchmarking in tests, allocation accounting

**Description**:
Build the synthetic 100-chapter, 150,000-word fixture, measure parse plus serialise time and the retained size of one `BookDocument` clone versus the pre-M4 `String` representation, and after an edit of one chapter the number of shared `Arc`s. Assertions on the time bound only under `--release`; in debug the test runs, records the time and asserts only the round trip (never `#[ignore]`). Record toolchain, hardware, inputs, flags and results in the task report for TASK-45.

**Test to write first** (TDD):
```
`parse_serialise_150k_words_under_500ms` (release) with an equality assertion on the serialised book; `clone_memory_at_most_1_5x_string_baseline` using a size-accounting helper; `edit_one_chapter_shares_99_of_100_arcs`; `unchanged_chapters_cause_zero_reencodes` with a counter around `serialise_chapter`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Measured numbers reported to TASK-45; if NFR-03 or NFR-04 fails, report the measurement, do not weaken the bound

---

### TASK-27 — Journal orchestration on the new engine (additive)

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-24, TASK-16
**Spec refs**: FR-13, FR-17, FR-21, FR-22, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/journal.rs`
**Agent**: rust-engineer
**Tech context**: Rust journal orchestration, lock scope visibility

**Description**:
Add to `journal.rs`, beside the legacy code: `apply_intent(&self, opened, intent)` (lock held in the function, `Baseline::verify`, structural validation, stage, apply with the fault points, clear, update caller state only after the intent is cleared) and `recover_intent(&self, id) -> Result<RecoveryOutcome>` (lock, probe manifest version, read intent, classify, apply or keep both, clear), re-export `RecoveryOutcome`. Transitional names; TASK-40 renames `recover_intent` to `recover_pending`. Validation here is structural only; per-kind validators arrive with TASK-34.

**Test to write first** (TDD):
```
Synthetic intent through `apply_intent`: final bytes equal `after`, intent gone, baseline refreshed. `recover_intent` with nothing pending -> `NothingPending`; with an interrupted run (fault at `WritePublished(0)`) -> `Replayed`; with the destination edited externally -> `KeptBoth{retained:n}` and the book still loads; an external manifest change before `apply_intent` -> `ExternalChange` and no file touched; intent with version 3 -> `UnsupportedVersion`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Legacy `recover_pending` and legacy intents still compile and pass

---

### TASK-28 — Loader: parse once, BookDocument, sidecars, Baseline, fail-closed legacy prose

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-16, TASK-19, TASK-20, TASK-23, TASK-08
**Spec refs**: FR-06, FR-07, FR-09, FR-11, FR-19, FR-20, FR-28, FR-03
**Files in scope**: `crates/stesura-core/src/storage.rs`
**Agent**: rust-engineer
**Tech context**: Rust storage loader, lossless load

**Description**:
Rework `Library::load` per §4.3: lock, refuse a pending intent, read the manifest through `BookFile` with the version probe and `Manifest::validate`, read each chapter once (bytes into the `Baseline`), parse with `markdown::parse_chapter` (never fails on content), read sidecars if present (absence recorded) and note and Darling bodies the indexes list, assemble the `BookDocument`. `OpenedBook` gains `document()` and the `Baseline`; `verify` uses `Baseline` and returns `ExternalChange`. `prose()` and `chapter_prose()` return the visible text only for a chapter that `is_plain_prose` and `ProtectedContent` otherwise (AD-10). The old `markdown: Vec<String>` field and legacy save paths stay until TASK-35, so the legacy paths keep compiling.

**Test to write first** (TDD):
```
Golden loads: a book whose chapters hold a heading, a list, a table, a link, CRLF each loads; the mixed book (three chapters, only the second holds a heading and a table) loads with the other two typed (rewrites the whole-book-rejection tests); `prose()` on a non-plain chapter -> `ProtectedContent`, on a plain chapter equals the old prose; non-UTF-8 chapter/body/sidecar -> `InvalidEncoding`; missing chapter -> `Io(NotFound)`; sidecar v3 -> `UnsupportedVersion`; malformed or duplicate-id sidecar -> `InvalidSidecar`; every failure leaves the directory snapshot identical; pending intent -> `RecoveryRequired`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Load reads each chapter exactly once (counter test)

---

### TASK-29 — GUI: library_text.rs with EN/IT messages for DamageReason and RecoveryOutcome

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-18, TASK-24
**Spec refs**: FR-27, NFR-11, NFR-08
**Files in scope**: `src/ui/library_text.rs`, `src/ui.rs` (one `mod library_text;` line only)
**Agent**: gnome-app-developer
**Tech context**: GTK application string tables, tr() EN/IT pairs

**Description**:
New module with `damage_text(id: Uuid, reason: DamageReason) -> String` (names the first eight characters of the directory UUID and the reason in words, ending "Nothing was changed.") and `recovery_text(outcome: RecoveryOutcome) -> String` (singular and plural pair for `KeptBoth{retained}`), each an English and Italian `tr()` pair chosen by exhaustive `match`. No path, `/` or `.toml` appears. The functions are consumed by TASK-43; until then unused-code warnings are expected for this file. `src/` cannot be built on the host (GTK 4.14), CI only.

**Test to write first** (TDD):
```
Unit tests in the module: for each of the 4 `DamageReason` and 3 `RecoveryOutcome` variants (and `retained` 1 and 2) the English and Italian outputs are non-empty and different; the damaged text contains the first eight characters of the given UUID; no output contains `/`, `\` or `.toml`. Authored locally; executed by CI.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions: verified by the CI workspace run (this task cannot be built on the host)
- [ ] CI-only verification recorded
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (here: §8 accessibility; library-row states have no canon IDs, see the CANON GAP in spec §6.1); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-30 — Builders and validators for text, document and append operations

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-27, TASK-28, TASK-21, TASK-17
**Spec refs**: FR-13, FR-15, FR-09, FR-04
**Files in scope**: `crates/stesura-core/src/storage/journal/text_save.rs`, `crates/stesura-core/src/storage/journal/append.rs`
**Agent**: rust-engineer
**Tech context**: Rust intent builders over typed documents

**Description**:
In `text_save.rs`: `build_document_intent(opened, next: &BookDocument) -> Result<Option<Intent>>` producing `OperationKind::Text` or `Document` with writes only for chapters not `Arc::ptr_eq` with the baseline and sidecars whose serialised bytes differ (equal bytes -> no write, `None` when nothing changed, FR-09), manifest untouched; `InvalidStructuralEdit` when chapter IDs or order differ; `DuplicateIdentifier`. In `append.rs`: the append builder (new chapter write, then manifest write last). Each module exposes a `validate(&Intent) -> Result<()>` re-checking its invariants (chapter writes only for chapters the manifest names, appended chapter parses to the claimed text) with `CorruptJournal`, wired into the dispatch by TASK-34. Legacy builders stay until TASK-40.

**Test to write first** (TDD):
```
Edit confined to chapter 2: intent holds exactly one chapter write whose `after` equals `serialise_chapter` and whose `before` equals the baseline bytes; an unchanged document -> `None`; changed sidecar included in the same intent and unchanged sidecars omitted; duplicate identifier -> `DuplicateIdentifier`; changed chapter order -> `InvalidStructuralEdit`; append builds chapter write then manifest write last; validator rejects a tampered `after` for the wrong chapter id with `CorruptJournal`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-31 — Builders and validators for split and merge

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-27, TASK-28, TASK-21
**Spec refs**: FR-15, FR-08, FR-13, FR-17
**Files in scope**: `crates/stesura-core/src/storage/journal/merge_change.rs`
**Agent**: rust-engineer
**Tech context**: Rust structural-edit intents, text conservation

**Description**:
Add split and merge builders and validators over `FileWrite` beside the reversible commands (co-location, review I5): split uses the visible-text offset and `ChapterDocument::split`, merge uses `Body::merged` and takes the right chapter's `LineEnding`; the validators compare visible text and refuse a non-conserving or tampered intent with `CorruptJournal`. A split inside an unknown inline or on an atomic block -> `ProtectedContent` and no intent. Legacy intent helpers stay (dead after TASK-34) until TASK-37. The public `split_chapter`/`merge_chapters` methods live in `journal.rs` and are switched by TASK-34.

**Test to write first** (TDD):
```
Split at 0 and at the end gives an empty half; split inside an unknown inline -> `ProtectedContent`, no intent built; merge result visible text equals left + virtual newline + right and takes the right ending; validator accepts a builder output and refuses (`CorruptJournal`) an intent whose halves do not conserve the text and one with two writes to one file. Retargets `split_recovery_rejects_conflict_and_nonconserving_intent` and `merge_recovery_rejects_nonconserving_intent_and_external_change` to the new types in the new tests, keeping their assertions.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-32 — Delete and restore on the generalised journal, archive at version 2

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-27, TASK-28
**Spec refs**: FR-15, FR-11, FR-13, FR-17
**Files in scope**: `crates/stesura-core/src/storage/journal/deletion.rs`
**Agent**: rust-engineer
**Tech context**: Rust reversible deletion with archive, journal intents

**Description**:
Switch `delete_chapter` and `restore_deleted_chapter` (they live in this file) to `apply_intent`: delete writes the `.deleted-<uuid>.toml` archive at `schema_version = 2` then the manifest (manifest last) and removes no chapter file; restore recreates the manifest entry at the archived index; per-kind validators refuse an archive whose chapter text differs from the intent (`CorruptJournal`) and an archive at another version (`UnsupportedVersion`). The legacy helpers stay dead until TASK-36. Existing tests that simulate an interrupted delete or restore are retargeted to `recover_intent` with unchanged assertions.

**Test to write first** (TDD):
```
Delete then restore round trip restores manifest order and chapter bytes; delete interrupted at `WritePublished(0)` then `recover_intent` -> `Replayed` and the book loads; archive with `schema_version = 3` -> `UnsupportedVersion`; archive text differing from the intent -> `CorruptJournal`; no write removes a `Chapter` file; an external manifest change before delete -> `ExternalChange` and no file modified.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-33 — Metadata change builders (rename, reorder) on the generalised journal

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-27, TASK-28
**Spec refs**: FR-15, FR-20
**Files in scope**: `crates/stesura-core/src/storage/metadata_change.rs`
**Agent**: rust-engineer
**Tech context**: Rust manifest-only journal intents

**Description**:
Replace the legacy intent construction in `metadata_change.rs` by `OperationKind::Metadata` builders with one manifest write (the `Library::set_chapter_title` and `move_chapter` entry points live in `storage.rs` and are switched by TASK-35). Invalid title -> `InvalidTitle`, no intent; reorder validates through `Manifest::validate`. The `Conflict` references in this file become `ExternalChange`.

**Test to write first** (TDD):
```
Rename builds one manifest write whose `after` has the new title; reorder builds one manifest write with the new order; empty or oversized title -> `InvalidTitle` and no intent; reorder to an unknown id -> `InvalidStructuralEdit`; both retain the existing structural-command undo tests with `ExternalChange` instead of `Conflict`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-34 — journal.rs: switch save_document, split, merge, save_manuscript and per-kind dispatch

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-30, TASK-31, TASK-32, TASK-33, TASK-27
**Spec refs**: FR-13, FR-15, FR-17, FR-20, FR-22, FR-28
**Files in scope**: `crates/stesura-core/src/storage/journal.rs`
**Agent**: rust-engineer
**Tech context**: Rust journal orchestration, exhaustive operation dispatch

**Description**:
Add `save_document`; switch `split_chapter` and `merge_chapters` to the new builders and `apply_intent`; implement the exhaustive `match` on `OperationKind` that reaches each per-kind validator before staging and before recovery (a tampered intent is `CorruptJournal`); re-implement `save_manuscript` on the typed document in a transitional way (for each chapter whose projected text differs from its visible text, apply the whole-range `replace` on a clone, `ProtectedContent` if the chapter is not plain prose, then `save_document`), so plain books behave as before. Legacy `Intent`, `preflight`, `replay` and the bool `recover_pending` remain, dead for new data, until TASK-40. Dead-code warnings are expected until then, so clippy is run at TASK-40.

**Test to write first** (TDD):
```
`save_document` writes only changed files and updates the baseline after clear; a failed save leaves baseline and document unchanged; split at an offset in a plain chapter creates the second chapter and manifest with text conserved; merge conserves text; a tampered split intent injected on disk -> `recover_intent` returns `CorruptJournal` and keeps the intent; `save_manuscript` on a plain-prose book with one edited chapter writes only that chapter.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] No behaviour change for plain-prose books

---

### TASK-35 — storage.rs: save, save_chapter, append_chapter, title and move on the new engine

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-30, TASK-28, TASK-33
**Spec refs**: FR-09, FR-15, FR-20, FR-28, NFR-06
**Files in scope**: `crates/stesura-core/src/storage.rs`
**Agent**: rust-engineer
**Tech context**: Rust storage API on typed documents

**Description**:
Switch `save`, `save_chapter`, `append_chapter`, `set_chapter_title` and `move_chapter` to the TASK-30/TASK-33 builders and `apply_intent`; equal bytes write nothing (FR-09); `ProtectedContent` when the stored chapter is not plain prose; `UnsupportedText` for CR, NUL, U+FFFC; remove the `markdown: Vec<String>` field and every `markdown::encode`/`decode` call in this file; `Conflict` -> `ExternalChange`. Rewrite, not delete, `unsupported_source_is_rejected`-style tests so they assert preservation: a heading chapter loads, is saved unchanged and `save_chapter` is refused with `ProtectedContent`.

**Test to write first** (TDD):
```
One-chapter plain book: saving equal prose writes nothing (file hashes and mtime-independent snapshot equal); changed prose writes only that chapter; a chapter with a heading: `save_chapter` -> `ProtectedContent` and no write; prose with `\r`, NUL or U+FFFC -> `UnsupportedText`; external edit then `set_chapter_title` -> `ExternalChange`; `MultiChapterUnsupported` for `save` on a two-chapter book.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-36 — Remove legacy deletion intent code (cleanup)

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-34, TASK-32
**Spec refs**: NFR-05, NFR-06
**Files in scope**: `crates/stesura-core/src/storage/journal/deletion.rs`
**Agent**: rust-engineer
**Tech context**: Rust dead-code removal with test retargeting

**Description**:
Delete the legacy delete/restore intent helpers and their `Conflict` uses now dead, retarget remaining tests from the bool `recover_pending` to `recover_intent` keeping each assertion; no test removed without an equal-or-stronger replacement listed in the notes.

**Test to write first** (TDD):
```
Before deleting, run `cargo test --locked -p stesura-core deletion` and record the passing list; after, every name is present (or listed as merged) and passes; `grep -n "Conflict\|Intent {" deletion.rs` shows no legacy uses.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-37 — Remove legacy split/merge intent code (cleanup)

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-34, TASK-31
**Spec refs**: NFR-05, NFR-06
**Files in scope**: `crates/stesura-core/src/storage/journal/merge_change.rs`
**Agent**: rust-engineer
**Tech context**: Rust dead-code removal with test retargeting

**Description**:
Delete the legacy split and merge intent helpers and `Conflict` uses; retarget remaining tests to `recover_intent` and `ExternalChange`; keep the reversible `StructuralCommand` code intact.

**Test to write first** (TDD):
```
Record the passing test list for `merge_change` before; after, each name is present or listed as merged and passes; `grep -n "Conflict" merge_change.rs` is empty.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)

---

### TASK-38 — MC-02 fault-injection matrix: every operation at every journal step

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-34, TASK-35, TASK-31, TASK-32, TASK-33
**Spec refs**: FR-16, FR-17, FR-18, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/journal/fault_matrix.rs`
**Agent**: test-writer-fixer
**Tech context**: Matrix fault-injection tests over a temp library

**Description**:
For each operation (text, document, append, split, merge, delete, restore, metadata) and each `FaultPoint` the run reaches (loop `fail_at(k)` for `k` in `1..=points()`), run it on a synthetic multi-chapter Unicode book, then reopen a fresh `Library`, assert the library lists the book (never damaged), `recover_intent` finishes, the book loads, and every word flushed before the failure is present (final bytes equal an uninterrupted run). Add: a second fault during the recovery of the first; a recovery where a destination is also edited externally -> `KeptBoth`, both versions present and `retained_copies` lists them; orphan `.tmp*` files from `WriteStaged` stay on disk, are never read or deleted and never make the book damaged or unloadable (stray `.tmp*` directory and symlink too). Assert the declared reach count per operation. Production code is not edited here; a failure is a defect reported to the owning task.

**Test to write first** (TDD):
```
The matrix is the test: expected 100 % of (operation, step) pairs pass (NFR-01); a counter test asserts the number of pairs executed equals the sum of declared reach counts so a skipped step fails; word-conservation check compares the set of words before and after.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Run time recorded; no `#[ignore]`

---

### TASK-39 — Integration tests: golden books, external change, retained copies, listing

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-34, TASK-35, TASK-28, TASK-22, TASK-18
**Spec refs**: FR-07, FR-09, FR-19, FR-20, FR-21, FR-23, FR-24, FR-25, FR-26, FR-28, NFR-01
**Files in scope**: `crates/stesura-core/src/storage/acceptance.rs`, `crates/stesura-core/tests/golden/books/**`
**Agent**: test-writer-fixer
**Tech context**: Rust integration tests over golden book directories

**Description**:
Golden books (one per modelled element and per preserved foreign syntax) copied to a temp library: load succeeds, non-plain `prose()` -> `ProtectedContent`, `save_document` with no edit stages no intent and leaves every file hash identical (FR-09); an edit in chapter 2 changes only that file. External-change matrix: edit of a chapter, the manifest, a sidecar read at load, creation of an absent sidecar, deletion of a sidecar and a chapter, each followed by `save`, `append_chapter`, `split_chapter`, `merge_chapters`, `delete_chapter`, `restore_deleted_chapter`, `set_chapter_title`, `move_chapter` -> `ExternalChange`, no intent, no file modified; two handles on one book (EC-34). Listing: a library with healthy, version-1, damaged-manifest, untrusted-journal and recoverable books lists correctly and recovery started from the listing returns the typed outcome. Retained copies: diverged recovery keeps the on-disk file and writes `conflicts/<intent>/...` readable through `read_retained`, and a later save, listing and load never delete or overwrite it (hash check).

**Test to write first** (TDD):
```
As described: each bullet is one `#[test]`; every one asserts a directory snapshot (names plus hashes) where the spec says "nothing modified". Fixtures are synthetic Unicode text only.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] No real manuscripts or personal data in fixtures

---

### TASK-40 — Remove the legacy journal; recover_intent becomes recover_pending

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: no
**Depends on**: TASK-36, TASK-37, TASK-38, TASK-39
**Spec refs**: FR-22, FR-20, NFR-05, NFR-06, FR-13
**Files in scope**: `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/fault_matrix.rs`, `crates/stesura-core/src/storage/acceptance.rs`, `crates/stesura-core/src/storage/journal/deletion.rs`, `crates/stesura-core/src/storage/journal/merge_change.rs`, `crates/stesura-core/src/storage/journal/text_save.rs`, `crates/stesura-core/src/storage/journal/append.rs`, `crates/stesura-core/src/editing_session.rs`
**Agent**: rust-engineer
**Tech context**: Rust legacy removal, public API rename

**Description**:
Delete the legacy `Intent` (optional-section struct), `preflight`/`replay` if-chains, legacy builders and bool `recover_pending`; rename `recover_intent` to `pub fn recover_pending(&self, id) -> Result<RecoveryOutcome>` and update every caller in tests (compile-only retargeting in `fault_matrix.rs`, `acceptance.rs`, `deletion.rs`, `merge_change.rs`, `editing_session.rs`). `has_pending_save` unchanged. Run clippy here: `cargo clippy --locked -p stesura-core --all-targets -- -D warnings`. `journal.rs` and every file in `storage/` ends under 800 lines (NFR-05). Public API breaks (`recover_pending` type, `Library::list`, `Conflict`) are listed in the task notes for the PR.

**Test to write first** (TDD):
```
Run the whole core suite before and after; test names retained or listed as merged. New assertion: `recover_pending` on a book with nothing pending returns `NothingPending`; with an interrupted save returns `Replayed`; with a diverged destination returns `KeptBoth{retained>=1}`. `wc -l` check: no file under `crates/stesura-core/src/storage/` above 800 lines.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Clippy `-D warnings` clean on `-p stesura-core` (dead-code warnings from the migration are gone)

---

### TASK-41 — Manuscript over Arc<ChapterDocument>; EditingSession unchanged signatures

**Wave**: 11
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: no
**Depends on**: TASK-40
**Spec refs**: FR-10, FR-08, FR-28, FR-20, NFR-03, NFR-04
**Files in scope**: `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/editing_session.rs`, `crates/stesura-core/src/editing_session/projected_group.rs`, `crates/stesura-core/src/storage/journal.rs`
**Agent**: rust-engineer
**Tech context**: Rust shared-structure manuscript projection, undo history cost

**Description**:
Rewrite `manuscript.rs` internals to `Vec<Arc<ChapterDocument>>`: `Manuscript::new(Vec<ChapterDocument>)`, `chapters()`, `from_book` cloning Arcs without parsing, `project` over visible text, `replace` resolving positions through each chapter's `OffsetIndex` with `Arc::make_mut`, the unchanged cross-chapter policy, `ProtectedContent` including a middle chapter holding an unknown block, `changed_chapters` by `Arc::ptr_eq` (`InvalidStructuralEdit` when ids or order differ). Remove `ChapterText`. `Position`, `Span`, `Projection` and every `EditingSession`/`ProjectedGroup` signature are unchanged; their errors gain `ProtectedContent` and `Conflict` becomes `ExternalChange`. Replace the transitional `save_manuscript` in `journal.rs` by the ptr_eq-based version through `save_document`.

**Test to write first** (TDD):
```
The 6 existing projection tests keep their expectations for plain prose; `from_book` performs 0 parses and 0 serialisations (counter); `replace` across a middle chapter holding an unknown block -> `ProtectedContent` and the manuscript `==` its previous value; an edit removing the virtual newline -> the existing boundary error and no change; `changed_chapters` returns exactly the non-ptr-equal chapters; `Arc::make_mut` copies only edited chapters; the 29 `editing_session` tests pass with `ExternalChange` retargeting and equal assertions; a session meeting `ExternalChange` is invalidated (`requires_reopen`, EC-33).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] No `EditingSession` public signature changed (compare `cargo doc` item list or `git diff` of `pub fn`)

---

### TASK-42 — Remove Error::Conflict and the old markdown codec; documentation sweep

**Wave**: 12
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-41
**Spec refs**: FR-20, FR-06, NFR-05, NFR-10, NFR-08
**Files in scope**: `crates/stesura-core/src/error.rs`, `crates/stesura-core/src/markdown.rs`, `crates/stesura-core/src/lib.rs`
**Agent**: rust-engineer
**Tech context**: Rust public API cleanup, Rustdoc

**Description**:
Remove `Error::Conflict`, `markdown::encode`, `markdown::decode` and any residual `UnsupportedText` use that meant "content unsupported at load"; narrow `UnsupportedText` documentation to reserved characters; ensure all new public items carry Rustdoc with `# Errors`. Update the module-level docs of `lib.rs` for the new modules. The GUI still references `Conflict` and `markdown::decode` until TASK-43, which is CI-verified.

**Test to write first** (TDD):
```
`cargo build --locked -p stesura-core` fails to compile if any reference remains, so first write a test that matches `Error` exhaustively without `Conflict` (compiles only after removal) and run `cargo doc --no-deps -p stesura-core` with `RUSTDOCFLAGS="-D warnings"` expecting 0 warnings for the new modules.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] Core: clippy, fmt, tests green with `-p stesura-core`; `Error` still not `#[non_exhaustive]`

---

### TASK-43 — GUI: listing with damaged and recoverable rows, typed recovery outcome

**Wave**: 12
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: yes
**Depends on**: TASK-41, TASK-40, TASK-29, TASK-11, TASK-18
**Spec refs**: FR-27, FR-26, FR-25, FR-28, NFR-11
**Files in scope**: `src/ui.rs`, `src/ui/error_text.rs`
**Agent**: gnome-app-developer
**Tech context**: GTK 4 / libadwaita list rows, accessibility labels, EN/IT

**Description**:
`refresh_library` consumes `LibraryListing`: openable rows stay buttons, `RecoveryPending` rows stay buttons that start the existing in-place recovery prompt, damaged rows are focusable non-activatable `gtk::Label` rows whose text and accessible label come from `library_text::damage_text`; all-damaged libraries show the damaged rows and the create entry, not the empty-library text (EC-03/04/39). The `has_pending_save` error collapse at `ui.rs:76` is removed (EC-40). `recover_selected` matches `RecoveryOutcome` exhaustively and shows `library_text::recovery_text` in `library_status`, refreshes the list and returns focus to the title entry as for `Replayed` (EC-41); it stays a no-op while a book is open (EC-42). Replace `markdown::decode` and `Conflict` uses; `prose()` `ProtectedContent` shows the existing error message path. 0 new modal dialogs and 0 focus changes while in a book. Remove the `Conflict` arm from `error_text.rs`. GUI crate unbuildable on the host (GTK 4.14): CI only.

**Test to write first** (TDD):
```
GTK has no `#[test]`s, so the task extracts the row decision into a pure function `row_kind(&LibraryListing) -> Vec<RowKind>` in `ui.rs` and writes its unit test first: healthy -> Button, recoverable -> Button (recovery prompt), damaged -> Label; an all-damaged listing yields only Label rows and the create entry, not the empty-library text. Authored locally and executed by CI; the end-to-end flow is asserted by the smoke of TASK-44.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions: verified by the CI workspace run (this task cannot be built on the host)
- [ ] CI-only: `cargo clippy --locked --workspace --all-targets -- -D warnings` and the `--smoke` run are the verification
- [ ] Library rows keep the pre-canon surface; accessible names and text states do not rely on colour (bible §8)
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (here: §8 accessibility; library-row states have no canon IDs, see the CANON GAP in spec §6.1); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-44 — GUI smoke flows for damaged, recoverable and recovered books

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: no
**Depends on**: TASK-43, TASK-41, TASK-29
**Spec refs**: FR-27, FR-26, FR-28, NFR-11
**Files in scope**: `src/ui/failure_smoke.rs`, `src/ui/projected_group_smoke.rs`
**Agent**: gnome-app-developer
**Tech context**: GTK smoke test under Xvfb, headless UI assertions

**Description**:
Extend `failure_smoke.rs`: create a library with a healthy, a version-1, a corrupt-manifest and a pending-intent book; assert the listing yields a button, two labels and a recoverable button, the damaged label text and accessible label are non-empty and name no path, recovery returns the expected outcome and the outcome message is shown; a diverged recovery shows the kept-both message. Adjust `projected_group_smoke.rs` to the new `Manuscript`/`ChapterDocument` API (visible text instead of `ChapterText.prose`) with assertions unchanged. GUI unbuildable on the host; the `--smoke` run in CI is the verification.

**Test to write first** (TDD):
```
The smoke flow is the test: `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` must exit 0 and print the new assertions in CI. Authored locally; reported as authored, not observed red, unless a CI run shows it.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions: verified by the CI workspace run (this task cannot be built on the host)
- [ ] CI-only verification; do not claim a local green
- [ ] Smoke covers focus order of damaged rows (keyboard reachable) per NFR-11
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (here: §8 accessibility; library-row states have no canon IDs, see the CANON GAP in spec §6.1); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-45 — Final verification, evidence and DEVELOPMENT.md checkpoint

**Wave**: 14
**Status**: archived
**Archived-date**: 2026-12-22
**Parallel**: no
**Depends on**: TASK-42, TASK-44, TASK-26, TASK-25, TASK-04
**Spec refs**: NFR-01, NFR-02, NFR-03, NFR-04, NFR-05, NFR-07, NFR-09, NFR-10, FR-12
**Files in scope**: `DEVELOPMENT.md`
**Agent**: rust-engineer
**Tech context**: Verification gates, evidence recording

**Description**:
Run every gate that the host permits and record exact results: `cargo test --locked -p stesura-core`, `cargo clippy --locked -p stesura-core --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `cargo build --locked -p stesura-core --no-default-features`, `cargo tree -p stesura-core --no-default-features` (no GTK, GIO or GLib), `cargo doc --no-deps -p stesura-core` (0 warnings), `cargo test --locked -p stesura-core --release markdown::properties`, `git diff --exit-code Cargo.lock`, `python3 tests/test_packaging.py`. Workspace forms (`cargo test --locked --workspace`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `--smoke`) cannot run on the host (GTK 4.14 < 4.22 floor); mark them "CI pending" until the exact-SHA run is observed. Add the M4 checkpoint to `DEVELOPMENT.md`: requirement IDs, changes, test counts before and after (assessment baseline: markdown 2, manuscript 6, journal 19, storage 15 counted not run), the TASK-26 measurements with toolchain and hardware, the list of deliberate contract changes, the largest-file complexity disclosure (no complexity tool available means state it as unmeasured), the ADR-15 status (Proposed, owner approval pending) and the next step (M5 blocked on approval).

**Test to write first** (TDD):
```
Written first and run red: a checklist command per gate with its expected exit code, plus `grep -c "M4 checkpoint" DEVELOPMENT.md` must print 1 and `grep -c "ADR-15" DEVELOPMENT.md` at least 2 after the edit. Every gate listed exits 0 or is explicitly marked CI-only.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (assertion red against a compiling stub)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests: `cargo test --locked -p stesura-core`; `cargo fmt --all -- --check`; `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` (from TASK-40 on; earlier waves tolerate only the documented migration dead-code warnings)
- [ ] No CI result is recorded as passed before it is observed
- [ ] Owner approval of ADR-15 requested, not assumed

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list.
7. Tasks in one wave own disjoint files. A task that finds a defect in a file owned by another task reports it to the orchestrator and does not edit it.
8. Every red phase is an assertion failure against a compiling stub; the crate must compile at the end of every task. Distinguish authored tests from executed tests and never claim an unobserved red or green result (AGENTS.md section 2).
9. Existing tests are kept or rewritten with an equal or stronger assertion (NFR-06); each deliberate contract change is listed in the task's completion note for the PR description.
10. No crate is added to `Cargo.lock` (NFR-07); the core stays GTK-free (NFR-09). New `Error` variants carry no path or parser text and `Error` is never `#[non_exhaustive]` (NFR-08).
11. Tasks touching `src/` (TASK-11, 29, 43, 44) are verified only by the exact-SHA CI run; report them as "authored, CI pending" until observed.
12. ADR-15 is never marked Approved by this plan; owner approval is a gate for M5.

---

## 6. Plan Changes

<!-- Append-only log. -->

- 2026-12-20 | TASK-21 | added | split and merge primitives (`ChapterDocument::split`, `Body::merged`) are needed by spec §5.1.5 but absent from §5.1.1 | none
- 2026-12-20 | TASK-01..TASK-45 | added | additive-then-remove migration ordering (new engine and loader beside legacy, public entry points switched in wave 8, legacy removed in waves 9-12) so the crate compiles after every task | none
- 2026-12-20 | TASK-25, TASK-38, TASK-39 | added | test-writer-fixer assigned to the three pure test-suite tasks (property suite, fault matrix, integration tests); no production file is in their scope | none
- 2026-12-20 | TASK-04, TASK-45 | added | documentation tasks assigned to rust-engineer: the roster has no technical-writer, and the content is an ADR and a verification checkpoint close to the core code; no general-purpose agent is used anywhere in this plan | none
- 2026-12-20 | TASK-31, TASK-33 | changed | `split_chapter`/`merge_chapters` live in `journal.rs` and `set_chapter_title`/`move_chapter` in `storage.rs`, so their switch is done by TASK-34 and TASK-35 rather than in the builder files | none
- 2026-12-20 | TASK-34, TASK-41 | added | transitional `save_manuscript` (whole-range replace on plain chapters) in TASK-34, replaced by the ptr_eq version in TASK-41, because `Manuscript` is flipped last | none
- 2026-12-21 | TASK-25a | added | property suite (TASK-25) exposed codec round-trip defects in escape/serialise/inline/parse/edit (48+87+1400 counterexamples; e.g. text `~` inside a Strike mark serialises to `~~~~~` and reparses as an Unknown block); fix task inserted before wave 6, tests not weakened | none
- 2026-12-21 | TASK-32 | changed | delete/restore now verify the Baseline while legacy mutators still leave it stale, so 2 editing_session tests (deletion_undo_redo_restores_chapter_and_rejects_tampered_archive, mixed_structural_commands_undo_and_redo_in_order) fail with ExternalChange until wave 8 switches all entry points; waves 7 and 8 are committed together once green | none
- 2026-12-21 | TASK-35 | changed | blocked in wave 8: storage.rs cannot reach apply_intent/builders (private to journal) and the `markdown` field is still used by legacy code owned by TASK-34/36/37; TASK-35 re-run after TASK-34 (sequential), with authorised edits: widen apply_intent to pub(in crate::storage), re-export builders from journal.rs, replace apply_metadata_change by metadata_intent+apply_intent in metadata_change.rs, keep `markdown` as a transitional mirror until TASK-36/37 [LP-IMPACT: none]
- 2026-12-21 | TASK-36, TASK-37 | changed | after wave 8 eleven legacy structural tests (5 in merge_change.rs, 6 in editing_session.rs) fail on stale baselines (ExternalChange/InvalidLocation); TASK-36/37 are run first and own porting deletion/merge/split structural commands to the new engine and fixing these tests (fixtures reload; assertions never weakened); TASK-38/39 run after them; waves 7-9 are committed together once green [LP-IMPACT: none]
