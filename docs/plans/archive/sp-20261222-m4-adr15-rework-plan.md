> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] M4 rework to the approved ADR-15 (revised 2026-12-22)

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 4
```

**Date**: 2026-12-22
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-23
**Spec ref**: `docs/specs/sp-20261222-m4-adr15-rework-spec.md`

---

## 1. Context

This plan reworks Milestone 4 of the Stesura 1.0 long plan to the ADR-15 revised and approved on 2026-12-22. It covers the codec and document model (Pandoc Markdown subset, bold, section markers, inline placeholders, canonical-or-unknown), the storage layout and manifest (one TOML-headed file per item, `toml_edit`, `schema_version = 2`, no sidecar indexes, no `loose/` code) and the journal and recovery (one intent shape, keep-both `conflicts/` directory), plus a Pandoc conformance test required in CI. The GTK editor is adapted only at call sites. All code lives in the worktree `/home/stesura-dev/stesura-m4rework` on branch `feature/m4-rework-adr15` (from `origin/main` 467ab0a); every path below is relative to it. The spec's three waves (a), (b), (c) are the three commit groups of this plan; the execution waves of section 3 are finer, so that each ends in a state where the workspace builds. Nothing is pushed, no PR is opened and no workflow is dispatched until the owner authorizes it (spec NFR-13); exact-SHA CI results stay PENDING in the checkpoint.

**Code assessment ordering.** The assessment's debt that must go first is placed in Wave 1: the `storage.rs` size ceiling (TASK-01) and the missing pinned Pandoc in CI (TASK-02). The shared compile unit of (a) and (b) (assessment cross-module concern 1) is handled inside group (a): TASK-07 to TASK-09 remove `PlaceholderRecord`, `annotations.toml` and `SceneId` with every caller, so group (a) commits on a building workspace (spec MR-01).

**Parallelism decision.** All Rust tasks of `stesura-core` share one worktree and one Cargo target directory: a failing test written by one task breaks the build of any concurrent task in the same crate, even with disjoint files. So tasks that compile the core crate run one per wave; tasks run in the same wave only when they touch different crates or no Rust at all (Wave 1: core refactor with CI file; Wave 22: shell with golden regeneration). This is recorded in section 6.

**Spec gaps.** none blocking. Spec OQ-27 (no `docs/canon/spec/`, so no Spec Impact delta) and the absence of a help root (no §6.3, so no help-update wave) are noted; the owner decides whether to seed the spec canon before close. Open questions OQ-28 to OQ-36 are decided in section 6.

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
    T01 --> T03
    T03 --> T04
    T04 --> T05
    T05 --> T06
    T06 --> T07
    T07 --> T08
    T08 --> T09
    T09 --> T10
    T10 --> T11
    T11 --> T12
    T12 --> T13
    T02 --> T14
    T13 --> T14
    T14 --> T15
    T15 --> T16
    T16 --> T17
    T17 --> T18
    T18 --> T19
    T19 --> T20
    T20 --> T21
    T12 --> T21
    T21 --> T22
    T22 --> T23
    T22 --> T24
    T23 --> T25
    T24 --> T25
    T25 --> T26
    T26 --> T27
    T27 --> T28
    T12 --> T28
    T28 --> T29
    T29 --> T30
    T30 --> T31
    T31 --> T32
    T32 --> T33
    T33 --> T34
    T34 --> T35
    T35 --> T36
```

---

## 3. Execution Waves

Each wave starts only when the previous wave is fully `[x]`. A commit task ends each of the three groups; the local commit is the only publication step in this plan.

### Wave 1 — (a) codec and document model: Debt first: test relocation and CI Pandoc pin

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-01 | Prelude: move the `storage.rs` tests out to `storage/tests.rs` (tech debt first) (rust-engineer) | ✓ | — |
| TASK-02 | CI: pinned Pandoc 3.15 install step, oracle-ran guard and pin contract test (infra-ops) | ✓ | — |

### Wave 2 — (a) codec and document model: Oracle harness

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-03 | a1: Pandoc oracle harness, Lua structure writer, skip rules and first conforming samples (rust-engineer) | — | TASK-01 |

### Wave 3 — (a) codec and document model: Bold marks

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-04 | a2: bold and bold-plus-italic marks in the codec and the model (rust-engineer) | — | TASK-03 |

### Wave 4 — (a) codec and document model: Attribute scanner and generic span

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-05 | a2: attribute scanner and typed generic span (rust-engineer) | — | TASK-04 |

### Wave 5 — (a) codec and document model: Escape table

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-06 | a2: oracle-driven escape table (single `RULES` source for parser and serialiser) (rust-engineer) | — | TASK-05 |

### Wave 6 — (a) codec and document model: Inline placeholder reminder

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-07 | a3: placeholder carries its reminder text inline (rust-engineer) | — | TASK-06 |

### Wave 7 — (a) codec and document model: Remove placeholder record and annotations

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-08 | a3: remove `PlaceholderRecord` and `annotations.toml` end to end; one demotion walk (rust-engineer) | — | TASK-07 |

### Wave 8 — (a) codec and document model: Section identity model

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-09 | a3: `SceneId` becomes `SectionId`; `SectionMark`, `Body::first_section` and `SectionBreak(SectionMark)` in the model and every caller (rust-engineer) | — | TASK-08 |

### Wave 9 — (a) codec and document model: Section grammar

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-10 | a3: section break, marker grammar, first section and empty sections in the codec (rust-engineer) | — | TASK-09 |

### Wave 10 — (a) codec and document model: Verse stanza

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-11 | a4: `Block::Verse` stanza replaces `ParagraphStyle::Poetry` (rust-engineer) | — | TASK-10 |

### Wave 11 — (a) codec and document model: Pure section identity

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-12 | a5: pure `section_identity::assign` (bare sections, later duplicates, deferral) (rust-engineer) | — | TASK-11 |

### Wave 12 — (a) codec and document model: Laws, goldens, oracle coverage

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-13 | a5: retarget property laws, hostile alphabet, chapter goldens, full oracle coverage and performance record (test-writer-fixer) | — | TASK-12 |

### Wave 13 — (a) codec and document model: Commit (a)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-14 | Commit (a): codec and document model gates and local commit (infra-ops) | — | TASK-02, TASK-13 |

### Wave 14 — (b) storage layout and manifest: TOML layer and manifest

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-15 | b1: `toml_edit` dependency, single TOML version gate, manifest read and rewrite keep unknown keys (rust-engineer) | — | TASK-14 |

### Wave 15 — (b) storage layout and manifest: Item-file codec and report types

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-16 | b2: item-file codec and load-report types (new modules, pure) (rust-engineer) | — | TASK-15 |

### Wave 16 — (b) storage layout and manifest: Records and book sections

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-17 | b2: records for notes, Darlings and section data; `BookDocument` with sections and section issues (rust-engineer) | — | TASK-16 |

### Wave 17 — (b) storage layout and manifest: File kinds and directory baseline

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-18 | b2: typed item `BookFile` kinds and the directory-level baseline `BookDir` (rust-engineer) | — | TASK-17 |

### Wave 18 — (b) storage layout and manifest: Item read path and load

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-19 | b2: item headers, `items` read path with per-item failure policy, load integration, mirror removed (rust-engineer) | — | TASK-18 |

### Wave 19 — (b) storage layout and manifest: Item write path, sidecars removed

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-20 | b2: item writes through the journal; `sidecar.rs` and the index files removed (rust-engineer) | — | TASK-19 |

### Wave 20 — (b) storage layout and manifest: Section identity in the save path

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-21 | b3: section identity wired into the text save, session persistence and sync-copy deferral (rust-engineer) | — | TASK-20, TASK-12 |

### Wave 21 — (b) storage layout and manifest: Error rename

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-22 | b4: `InvalidSidecar` becomes `InvalidItem`; error text hygiene in the core (rust-engineer) | — | TASK-21 |

### Wave 22 — (b) storage layout and manifest: Shell call sites and book goldens

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-23 | b4: shell call sites, catalog msgid and golden smoke for `InvalidItem` (gnome-app-developer) | ✓ | TASK-22 |
| TASK-24 | b4: regenerate the 25 golden books for the ADR-15 layout and review them against Pandoc (test-writer-fixer) | ✓ | TASK-22 |

### Wave 23 — (b) storage layout and manifest: Commit (b)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-25 | Commit (b): storage layout and manifest gates and local commit (infra-ops) | — | TASK-23, TASK-24 |

### Wave 24 — (c) journal and recovery: Intent validation

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-26 | c1: journal intent validation for item writes, `state_after` for items, stale `dead_code` removed (rust-engineer) | — | TASK-25 |

### Wave 25 — (c) journal and recovery: Recovery keep-both

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-27 | c2: recovery treats non-regular, symlinked and non-UTF-8 destinations and mid-publish divergence as keep-both (rust-engineer) | — | TASK-26 |

### Wave 26 — (c) journal and recovery: Section-aware split and merge

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-28 | c3: section-aware split and merge (rust-engineer) | — | TASK-27, TASK-12 |

### Wave 27 — (c) journal and recovery: Fault matrix

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-29 | c4: fault points and fault-matrix rows for item operations, with a completeness check (rust-engineer) | — | TASK-28 |

### Wave 28 — (c) journal and recovery: Fixture helper

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-30 | c5: core `fixture` helper `stage_pending_text_save` (rust-engineer) | — | TASK-29 |

### Wave 29 — (c) journal and recovery: Shell smoke via fixture

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-31 | c5: shell smoke stages its pending intent through the fixture helper (gnome-app-developer) | — | TASK-30 |

### Wave 30 — (c) journal and recovery: CI fixture smoke

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-32 | c5: CI fixture smoke step and golden files (infra-ops) | — | TASK-31 |

### Wave 31 — (c) journal and recovery: Commit (c)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-33 | Commit (c): journal and recovery gates and local commit (infra-ops) | — | TASK-32 |

### Wave 32 — close: Gates, count, floor

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-34 | Close: full local gates on a clean tree, measured test count, raised floor, release timing (infra-ops) | — | TASK-33 |

### Wave 33 — close: MC-01, MC-02, checkpoint

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-35 | Close: MC-01 and MC-02 evidence and the `DEVELOPMENT.md` checkpoint (CI pending) (rust-engineer) | — | TASK-34 |

### Wave 34 — close: Final commit and recheck

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-36 | Close: checkpoint commit, re-run gates at the final SHA, final report inputs (infra-ops) | — | TASK-35 |

---

## 4. Tasks

### TASK-01 — Prelude: move the `storage.rs` tests out to `storage/tests.rs` (tech debt first)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: NFR-06, NFR-07
**Files in scope**: `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/tests.rs`
**Agent**: rust-engineer
**Tech context**: Rust module refactor, no behaviour change

**Description**:
Assessment tech debt: `storage.rs` is at the 1,333-line ceiling, so every later task that grows it would break NFR-06. Move the `#[cfg(test)] mod tests` body verbatim into `storage/tests.rs` (declared as `#[cfg(test)] mod tests;`). Out of scope: any production-code change, any test edit.

**Test to write first** (TDD):
```
Characterisation (a pure move has no honest red phase). Record `cargo test --locked -p stesura-core -- --list | sort > $SCRATCH/before.txt` (431 tests). Failing check first: `grep -nE 'mod tests \{' crates/stesura-core/src/storage.rs` finds the inline test module(s). After the move the grep finds none (only `mod tests;` declarations remain), the sorted test list equals before.txt exactly, and `wc -l crates/stesura-core/src/storage.rs` is strictly below 1,333.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts (characterisation check, see above)
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] `storage.rs` is strictly below 1,333 lines and the sorted test list is identical to the 431-test baseline

---

### TASK-02 — CI: pinned Pandoc 3.15 install step, oracle-ran guard and pin contract test

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-59, NFR-03, NFR-04, OQ-30, OQ-33
**Files in scope**: `.github/workflows/application.yml`, `tests/test_packaging.py`
**Agent**: infra-ops
**Tech context**: GitHub Actions workflow, Python contract test

**Description**:
In the `checks` job, before "Core tests (counted)", add a step that downloads `pandoc-3.15-linux-amd64.tar.gz`, verifies sha256 `b1b952cf00581713d9141f571b1855bc40fc766061ea97e51bba6f48efa0ddac` (same as `container/Containerfile`), installs the static binary on the PATH and prints `pandoc --version`. After the counted core tests add a guard step (OQ-33 decision) that runs `cargo test --locked -p stesura-core --no-default-features markdown::pandoc_oracle -- --nocapture`, fails when the output contains `conformance check not performed` and fails when fewer than 1 oracle test ran. The workflow never sets or unsets `CI`. Out of scope: raising the test floor (close wave), the Flatpak workflow.

**Test to write first** (TDD):
```
Add to `tests/test_packaging.py` first (it fails because the step is absent): (1) parse `application.yml` and `container/Containerfile`; assert the workflow names the same PANDOC version `3.15` and the same sha256 as `ARG PANDOC_SHA256`; (2) assert the install step index is lower than the "Core tests (counted)" step index; (3) assert no `CI:` key is set or overridden anywhere in the `checks` job env; (4) assert the guard step greps for `conformance check not performed`. Then edit the workflow until `python3 tests/test_packaging.py` exits 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] `python3 tests/test_packaging.py` exits 0; workflow YAML parses
- [ ] End-to-end execution on a runner stays recorded as pending (OQ-30, NFR-13); nothing is pushed or dispatched

---

### TASK-03 — a1: Pandoc oracle harness, Lua structure writer, skip rules and first conforming samples

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-01
**Spec refs**: FR-58, FR-60, NFR-03, MR-14, OQ-12, OQ-19
**Files in scope**: `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `crates/stesura-core/src/markdown.rs`, `crates/stesura-core/tests/pandoc/structure.lua`, `docs/references/pandoc.md`
**Agent**: rust-engineer
**Tech context**: Rust test harness driving an external process (pandoc -f markdown -t structure.lua)

**Description**:
Create the `#[cfg(test)]` oracle: `structure.lua` prints one line per block (kind, style, inline tree, span ids and classes); the test renders the current model in the same notation and compares. Smart typography is folded on both sides (MR-14). Environment rules: `CI` non-empty and pandoc missing or not 3.15 fails naming Pandoc; `CI` unset and pandoc absent prints `pandoc 3.15 not found: conformance check not performed` and returns (counted passed, never `#[ignore]`); a local pandoc of another version fails. Samples: only constructs that already conform today (plain paragraphs, italic, underline, strike, flush, anchors, unknown blocks, chapter goldens that use only those). Goldens one process each; generated corpus batches of 100 paragraphs, document-start rules single-sample (decision OQ-19).

**Test to write first** (TDD):
```
Write first: `oracle_reports_missing_pandoc_in_ci` (spawn the check function with a fake PATH and CI=1: expects an Err whose text contains "Pandoc"); `oracle_skips_locally_with_message` (fake PATH, CI unset: returns Skipped and the message equals the exact string above); `oracle_renders_model_in_lua_notation` (model of `*a* [b]{.underline}` renders `Para[Emph[a] Space Span(.underline)[b]]` and equals the structure.lua output of `pandoc` on the same bytes). Then the harness makes all pass with real pandoc 3.15 on this host.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Oracle test is counted (not ignored); with real Pandoc 3.15 it compares 100% of the currently conforming samples with 0 mismatches
- [ ] `docs/references/pandoc.md` records the Lua writer, the smart-typography folding and the skip rules

---

### TASK-04 — a2: bold and bold-plus-italic marks in the codec and the model

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-03
**Spec refs**: FR-01, FR-02, FR-03, FR-21, MR-02, OQ-29
**Files in scope**: `crates/stesura-core/src/document/model.rs`, `crates/stesura-core/src/document/edit.rs`, `crates/stesura-core/src/markdown/inline.rs`, `crates/stesura-core/src/markdown/serialise.rs`, `crates/stesura-core/src/markdown/canonical.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Rust parser delimiter runs, Pandoc Markdown inline grammar

**Description**:
Add `Mark::Strong` (stays `Copy`). Parse `**x**` as Strong and `***x***` as `Strong(Emphasis(x))` (one model; `Paragraph::new` refuses an Emphasis whose only child is Strong). Type the five nesting shapes of MR-02. `_x_` and `__x__` stay unknown inlines. Decision OQ-29: an edit that would leave adjacent same-mark siblings, or a shape the parser would not read back, is refused with `ProtectedContent` and the document is unchanged (no normalisation in this milestone; revisit in M5). Extend the oracle with the bold samples.

**Test to write first** (TDD):
```
For each of `**a**`, `***x***`, `**a *b***`, `*a **b***`, `***a* b**`, `***a** b*`: assert parse gives the exact model of MR-02 and `serialise(parse(s)) == s`; for `****x****`, `**x*`, `* x*`, `** x**`, `_x_`, `__x__`: assert one `Unknown` inline with the raw bytes. Edit test: delete the text between `**a**` and `**b**` -> `ProtectedContent`, document equal. Oracle test passes on the new samples.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `serialise_body(parse_body(s)) == s` for every sample above
- [ ] The five nesting shapes match what Pandoc 3.15 reads (oracle)

---

### TASK-05 — a2: attribute scanner and typed generic span

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-04
**Spec refs**: FR-18, FR-21, MR-04, OQ-05
**Files in scope**: `crates/stesura-core/src/markdown/attributes.rs`, `crates/stesura-core/src/markdown.rs`, `crates/stesura-core/src/markdown/inline.rs`, `crates/stesura-core/src/document/model.rs`, `crates/stesura-core/src/document/edit.rs`, `crates/stesura-core/src/document/offsets.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Rust tokenizer for Pandoc attribute lists

**Description**:
New `markdown/attributes.rs` owns the `{...}` classification: underline, flush, anchor, placeholder, section marker, generic span, or reserved (unknown). Add `SpanAttributes` and `Inline::Span(SpanAttributes, Vec<Inline>)` with editable inner text and verbatim attribute bytes. Grammar per MR-04 (tokens `.class`, `#id`, `key=value` or `key="two words"`, at most 256 bytes, one space between tokens). A span in a span at any depth makes the outer bracket unknown; `Paragraph::new` refuses it with `InvalidDocument`.

**Test to write first** (TDD):
```
Scanner table test: accepts `.nuovo`, `#ref`, `k=v`, `k="two words"`, `.a #b k=v` and returns bytes verbatim; rejects (not a span): `#s-<uuid>`, `#a-<uuid>`, `#p-<uuid>`, `.placeholder` outside the exact form, `.underline .x`, `.flush .x`, `k="v}"`, `k="a\\b"`, two spaces, an LF, a 257-byte list (256 bytes accepted). Parse test: `[Ciao]{.nuovo}` -> Span with inner Text `Ciao`; `[**b** *i*]{.x}` keeps typed marks; `[[x]{.a}]{.b}` -> one Unknown inline. Edit test: insert inside the span text keeps the attributes byte for byte.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `SpanAttributes::new` returns `None` for every rejected list
- [ ] Oracle compares span ids and classes with Pandoc

---

### TASK-06 — a2: oracle-driven escape table (single `RULES` source for parser and serialiser)

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-05
**Spec refs**: FR-24, MR-22, MR-14
**Files in scope**: `crates/stesura-core/src/markdown/escape.rs`, `crates/stesura-core/src/markdown/parse.rs`, `crates/stesura-core/src/markdown/serialise.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `docs/references/pandoc.md`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Markdown escaping against Pandoc 3.15 semantics

**Description**:
Run the oracle over each MR-22 candidate and keep only the rules Pandoc 3.15 requires: `~x~`, `^x^`, `$x$`, `@name`, `^[x]`, a body-initial `%`, a line that is only `---`, `___` or `***`, a paragraph starting `| `, `1.`, `a)`, `(i)`, and a body paragraph exactly `+++` in an item body. All rules live in one `RULES` table read by both the parser and the serialiser. Quotes, apostrophes, dashes and dots are not escaped.

**Test to write first** (TDD):
```
One case per rule: serialise(prose with the construct) read by real pandoc yields the original visible text (oracle), and parse(serialise(x)) == x. Table test: parser and serialiser reference the same `RULES` const (compile-time shape: both call `escape::rules()`; a test fails if a rule id exists in only one side). Negative: `it's -- "ok"...` is serialised unescaped. Record in docs/references/pandoc.md every candidate Pandoc did NOT require.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Every escaped sequence has an oracle case; 0 mismatches
- [ ] Candidates Pandoc did not require are listed, not escaped

---

### TASK-07 — a3: placeholder carries its reminder text inline

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-06
**Spec refs**: FR-14, FR-15, FR-16, FR-17, FR-22, FR-23, MR-05
**Files in scope**: `crates/stesura-core/src/document/model.rs`, `crates/stesura-core/src/document/edit.rs`, `crates/stesura-core/src/document/offsets.rs`, `crates/stesura-core/src/markdown/inline.rs`, `crates/stesura-core/src/markdown/serialise.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `crates/stesura-core/src/storage/**`, `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/editing_session.rs`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Rust enum reshape with mechanical caller updates

**Description**:
`Inline::Placeholder(PlaceholderId)` becomes `Inline::Placeholder { id, reminder }`, written `[reminder]{#p-<uuid> .placeholder}` (reminder escaped like prose; empty reminder allowed). Reminder is excluded from visible text; the node is one U+FFFC. Resolving is `EditingSession::replace` over its one U+FFFC. Every storage and session caller is adapted in this task, keeping `PlaceholderRecord` alive until the next task so the workspace builds. `Paragraph::new` refuses LF, CR, NUL, U+FFFC in a reminder (`UnsupportedText`).

**Test to write first** (TDD):
```
Reminder text `a*b[c]\\`d«»` is written escaped and parses back equal; `[]{#p-<uuid> .placeholder}` is a typed placeholder with an empty reminder; an uppercase UUID makes it unknown; a reminder wrapped over two lines makes the block unknown; `Paragraph::new` with reminder `"a\nb"` returns `UnsupportedText`. Offsets: the visible text of `x[long reminder]{#p-<uuid> .placeholder}y` is `x\u{FFFC}y`. Session test: `replace` over exactly the U+FFFC removes the node, and Undo restores the original bytes. Anchor: `[]{#a-<uuid>}` keeps its id across edit, save and reload.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Anchor `[]{#a-<uuid>}` tests added in the same task (FR-14): id stable across edit, save, reload

---

### TASK-08 — a3: remove `PlaceholderRecord` and `annotations.toml` end to end; one demotion walk

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-07
**Spec refs**: FR-25, FR-35, MR-01, MR-07, FR-19
**Files in scope**: `crates/stesura-core/src/document/records.rs`, `crates/stesura-core/src/document/book.rs`, `crates/stesura-core/src/markdown/demote.rs`, `crates/stesura-core/src/markdown/parse.rs`, `crates/stesura-core/src/markdown.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/book_file.rs`, `crates/stesura-core/src/storage/sidecar.rs`, `crates/stesura-core/src/storage/baseline.rs`, `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/**`, `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/editing_session.rs`, `crates/stesura-core/src/storage/acceptance.rs`
**Agent**: rust-engineer
**Tech context**: Rust type removal across storage, journal and session callers

**Description**:
Remove `PlaceholderRecord`, `BookDocument::{placeholders,set_placeholders}`, `read_placeholders`, `BookFile::Annotations`, the annotations part of `sidecar.rs`, the annotations writes in `text_save.rs`, and the `annotations` journal file kind, with every caller and test, in this one task (MR-01: whoever removes a type adapts every caller). New `markdown/demote.rs` is the single demotion walk (duplicate anchor or placeholder becomes an unknown node with its canonical spelling) and replaces `parse.rs::keep_first_identifiers` and `book.rs::demote_*`; add crate-visible `parse_item_body` that demotes every identifier. `annotations.toml` is neither read nor written.

**Test to write first** (TDD):
```
Write first: (1) source-search test `no_first_text_vocabulary` asserting the strings `PlaceholderRecord`, `annotations.toml`, `BookFile::Annotations`, `resolved` are absent from `crates/stesura-core/src` outside test fixtures that assert absence; (2) `parse_item_body("[]{#a-<uuid>} [x]{#p-<uuid> .placeholder}")` -> two unknown inlines with identical bytes; (3) two chapters sharing one anchor id -> the later one is demoted to Unknown with canonical bytes via `demote.rs`; (4) a library directory containing a stray `annotations.toml` loads, saves, and the file is byte-identical afterwards (never read, never written). Existing placeholder tests are retargeted to the inline form with equal or stronger assertions and listed in the commit checkpoint.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `cargo build --locked --workspace` succeeds in this task (callers adapted)
- [ ] Pre-rework tests touching the removed record are retargeted or deleted with a reason recorded for the checkpoint (NFR-07)

---

### TASK-09 — a3: `SceneId` becomes `SectionId`; `SectionMark`, `Body::first_section` and `SectionBreak(SectionMark)` in the model and every caller

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-08
**Spec refs**: FR-08, FR-11, FR-22, MR-06, MR-01
**Files in scope**: `crates/stesura-core/src/document/**`, `crates/stesura-core/src/markdown/**`, `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/editing_session.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/**`
**Agent**: rust-engineer
**Tech context**: Rust data-model change, mechanical rename ripple

**Description**:
Rename `SceneId` to `SectionId`; add `SectionMark { Unmarked, Marked(SectionId) }`; `Block::SceneBreak(SceneId)` becomes `Block::SectionBreak(SectionMark)`; `Body::new(first_section, blocks, ending)`, `first_section()`, `sections()`; duplicate `SectionId` allowed inside a body (anchor/placeholder duplicates still `DuplicateIdentifier`); a body may have no block when its first section is marked; `is_plain_prose` is false for a Marked first section or any break. No new grammar yet: the parser still emits the current break spelling mapped to `SectionBreak(Marked(id))` until the next task. Callers in storage, journal, manuscript and session adapted in this task.

**Test to write first** (TDD):
```
`Body::new(Unmarked, [], ..)` -> InvalidDocument; `Body::new(Marked(s), [], ..)` ok with empty visible text; same SectionId twice ok; same AnchorId twice -> DuplicateIdentifier; `sections()` yields first then one per break in order; offsets: a SectionBreak counts one U+FFFC, a marker counts zero (text after a marked first section has the same offsets as without). `is_plain_prose` false for Marked first section and for a break (feeds FR-66).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `cargo build --locked --workspace` and the whole core suite pass; no zero-width Block exists (MR-06)

---

### TASK-10 — a3: section break, marker grammar, first section and empty sections in the codec

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-09
**Spec refs**: FR-06, FR-07, FR-09, FR-10, FR-11, FR-19, FR-22, FR-23, EC-02, EC-03, EC-04
**Files in scope**: `crates/stesura-core/src/markdown/parse.rs`, `crates/stesura-core/src/markdown/serialise.rs`, `crates/stesura-core/src/markdown/inline.rs`, `crates/stesura-core/src/markdown/canonical.rs`, `crates/stesura-core/src/markdown/attributes.rs`, `crates/stesura-core/src/document/edit.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `docs/FILE-FORMAT.md`, `docs/SPECIFICATION.md`
**Agent**: rust-engineer
**Tech context**: Rust block parser, Pandoc section-break and marker grammar

**Description**:
`***` alone is a typed `SectionBreak`; `[]{#s-<uuid>}` alone in its block is typed only as the first block or directly after a `***` (else unknown block; a second marker in a section is unknown). A bare `***` loads without an identifier and never gets one on opening (FR-09). A marker-only chapter, a trailing `***`, and two consecutive `***` round-trip byte for byte. The first-text spelling `*** {#s-<uuid>}` is an unknown block. Update FILE-FORMAT.md and SPECIFICATION.md §14.1 for the grammar.

**Test to write first** (TDD):
```
Placement table, each also serialised back to the same bytes: marker first block (typed, first_section Marked); marker after `***` (typed); marker-only chapter with and without final LF; chapter ending `***`; ending `***` + marker; two consecutive `***`. Unknown blocks with identical bytes: marker between paragraphs; second marker in a section; uppercase-UUID marker; malformed-UUID marker; `*** {#s-<uuid>}`. Bare `***` loaded then saved untouched leaves bytes identical (FR-20 seed). Oracle: break and marker structure equal Pandoc's.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Visible text excludes markers; one U+FFFC per break

---

### TASK-11 — a4: `Block::Verse` stanza replaces `ParagraphStyle::Poetry`

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-10
**Spec refs**: FR-04, FR-05, FR-21, MR-03
**Files in scope**: `crates/stesura-core/src/document/model.rs`, `crates/stesura-core/src/document/edit.rs`, `crates/stesura-core/src/document/offsets.rs`, `crates/stesura-core/src/markdown/parse.rs`, `crates/stesura-core/src/markdown/serialise.rs`, `crates/stesura-core/src/markdown/inline.rs`, `crates/stesura-core/src/markdown/canonical.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `docs/FILE-FORMAT.md`, `docs/SPECIFICATION.md`
**Agent**: rust-engineer
**Tech context**: Rust model and codec for line blocks

**Description**:
Add `Verse::new(lines)` (at least one non-empty line, no leading space or tab) and `Block::Verse`; remove `ParagraphStyle::Poetry` and all callers. Parse consecutive `| ` lines as one stanza; a bare `|`, `| ` with nothing, a two-space or tab-led line, or a mixed block makes the block unknown. Edits keep a canonical stanza: LF inside a line splits it, removing the LF joins; an edit that would leave an empty or space-led line is `ProtectedContent`.

**Test to write first** (TDD):
```
Two lines `| a\n| b` -> Verse of 2 lines, serialises identically, lines may carry marks; unknown (bytes identical): bare `|`, `| `, `|  x`, tab-led, mixed with a plain line. `Verse::new` errors: no line / empty line / space-led -> InvalidDocument; CR, NUL, U+FFFC -> UnsupportedText. Edit tests: insert text keeps it equal after round trip; LF splits; removing all text of a line -> ProtectedContent and document equal. Oracle: stanza equals Pandoc line block.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Source search: `Poetry` absent from the core crate

---

### TASK-12 — a5: pure `section_identity::assign` (bare sections, later duplicates, deferral)

**Wave**: 11
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-11
**Spec refs**: FR-09, FR-12, FR-13, MR-08, EC-27, EC-28
**Files in scope**: `crates/stesura-core/src/document/section_identity.rs`, `crates/stesura-core/src/document.rs`, `crates/stesura-core/src/document/book.rs`
**Agent**: rust-engineer
**Tech context**: Pure Rust function with injected id source

**Description**:
`pub(crate) fn assign(book, chapter, body, defer_duplicates, next_id) -> (Body, Vec<SectionAssignment>)`: a chapter with at least one break gets a fresh id for every `Unmarked` section; every later duplicate (book order) gets a new id with `copied_from = Some(old)` unless `defer_duplicates`; a sole unmarked section stays unmarked. Pure, idempotent, closure called exactly once per assignment. Also `BookDocument::section_issues()` duplicates half (`DuplicateSection { id, chapter, boundary }`), manuscript order, first keeps the id. Orphans are added with section items in wave (b).

**Test to write first** (TDD):
```
Counting closure. Cases: sole unmarked section -> unchanged, no assignment; one break, no markers -> both sections marked; two consecutive breaks -> both later sections marked; later duplicate -> new id + `copied_from`; `defer_duplicates=true` -> duplicate keeps id, bare sections still marked; second call on own output -> no assignments; duplicate in another chapter untouched when a different chapter is assigned; closure call count equals assignment count. `section_issues`: duplicate across two chapters lists only the later boundary with boundary index 0 for a first section.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] No I/O and no clock in the module (pure)

---

### TASK-13 — a5: retarget property laws, hostile alphabet, chapter goldens, full oracle coverage and performance record

**Wave**: 12
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-12
**Spec refs**: FR-19, FR-20, FR-24, FR-58, FR-61, FR-62, NFR-02, NFR-03, NFR-05, NFR-07, OQ-36, FR-66
**Files in scope**: `crates/stesura-core/src/markdown/properties.rs`, `crates/stesura-core/src/markdown/performance.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`, `crates/stesura-core/src/testing.rs`, `crates/stesura-core/tests/golden/chapters/**`
**Agent**: test-writer-fixer
**Tech context**: Property tests, golden fixtures, Pandoc oracle (test-only task)

**Description**:
Test-only. Retarget `properties.rs` laws (model round trip, byte-exact source round trip, 10,000 seeded cases each, exhaustive strings up to length 4 over at least 20 hostile characters, same laws for `parse_item_body`) to the ADR-15 grammar; extend `HOSTILE_ALPHABET` with `{ } + . - ^ $ @ %` (and `| ~ [ ] * _`); non-vacuity: the generator emits every node kind (Strong, Emphasis, Underline, Strike, Span, Verse, marked and unmarked SectionBreak, first-section marker, Anchor, Placeholder with and without text, Unknown block and inline) at least once. Regenerate the 23 chapter goldens (one per typed node kind and preserved foreign syntax, no first-text syntax) and review each against pandoc. Oracle covers every typed kind, 100% of chapter goldens and at least 1,000 generated paragraphs. Performance (decision OQ-36): the 150,000-word, 100-chapter fixture timing is printed and asserted only `#[cfg(not(debug_assertions))]` (at most 500 ms); CI does not assert it, the local release run in the close wave does. Production code changes are out of scope: a law failure is reported to the orchestrator, not patched here. Also add the FR-66 test: `Body::is_plain_prose` is false for bold, a break, a marked first section, a stanza, a span and a placeholder, and `Library::save` on a one-chapter book holding each returns `ProtectedContent` with the file bytes unchanged.

**Test to write first** (TDD):
```
The laws are the tests. Write the non-vacuity counter first (fails while a kind is absent from the generator), then extend the generator. Golden test: every file in `tests/golden/chapters` round-trips byte for byte and contains none of the strings `*** {#s-`, `annotations`, `resolved`. Oracle test: all goldens + 1,000 seeded paragraphs, 0 mismatches. Mutation proof recorded for the checkpoint: temporarily drop the Strong mark in the serialiser in a scratch copy -> the suite fails (FR-62).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Suite under 60 s on this host in the dev profile; whole suite output recorded
- [ ] Every one of the 431 baseline tests accounted for (kept, retargeted, or deleted with a reason) in a table handed to the final checkpoint task

---

### TASK-14 — Commit (a): codec and document model gates and local commit

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-02, TASK-13
**Spec refs**: NFR-06, NFR-13, FR-61, FR-67
**Files in scope**: `(git commit only; no source edits except gate-driven reports to the owning agent)`
**Agent**: infra-ops
**Tech context**: Local gate run and git commit, no push

**Description**:
Run the AGENTS.md §5 gates and, if all pass, create one local commit for wave (a) on `feature/m4-rework-adr15`. Re-read HEAD first (NFR-13). Do not push, open a PR or dispatch a workflow. A failing gate returns to the owning task, never to a weakened assertion.

**Test to write first** (TDD):
```
Gate script (exit codes recorded): `cargo test --locked -p stesura-core`; `cargo test --locked --workspace --no-default-features`; `cargo test --locked --workspace --all-features`; `cargo clippy --locked --workspace --all-targets -- -D warnings`; `cargo fmt --all -- --check`; `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke | diff - tests/golden/smoke-en.txt`; `python3 tests/test_packaging.py`; `python3 tests/test_catalogs.py`; `python3 tests/test_features.py`; `python3 tests/test_flatpak.py`; `cargo build --locked -p stesura-core --no-default-features`. Expected: all 0. Then `git log -1 --stat` shows the commit, tree clean.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] Commit message names FR-01..FR-25 and FR-58..FR-61 (chapters), ends with the attribution line
- [ ] Core crate builds with no GTK packages (`cargo tree -p stesura-core --no-default-features`)

---

### TASK-15 — b1: `toml_edit` dependency, single TOML version gate, manifest read and rewrite keep unknown keys

**Wave**: 14
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-14
**Spec refs**: FR-26, FR-27, FR-28, NFR-08, MR-16, EC-34, EC-35
**Files in scope**: `Cargo.toml`, `Cargo.lock`, `crates/stesura-core/Cargo.toml`, `crates/stesura-core/src/storage/toml_doc.rs`, `crates/stesura-core/src/storage/manifest.rs`, `crates/stesura-core/src/storage/metadata_change.rs`, `crates/stesura-core/src/storage/journal/deletion.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/error.rs`, `deny.toml`
**Agent**: rust-engineer
**Tech context**: toml_edit DocumentMut, schema version gate

**Description**:
Add `toml_edit = "0.22.27"` (the locked version; `Cargo.lock` gains 0 packages). `storage/toml_doc.rs` is the one version gate (replaces the three `VersionProbe` copies) plus an unknown-key counter over a `DocumentMut`. `Manifest` stays the typed `Eq` value view but is read without `deny_unknown_fields`, and rewritten by editing the baseline document, so unknown keys, comments and order survive. The strict check is removed in this same commit (ADR-15 item 1). The deleted-chapter archive keeps the chapter entry verbatim. `schema_version = 2` everywhere. `library.toml` untouched.

**Test to write first** (TDD):
```
`book.toml` with an unknown top-level key, an unknown nested key and a comment: loads; rename changes only the title line (diff of bytes); unknown-key count 2. Version gate table: 2 ok; 1, 3, missing, -1, "2", 2.0, duplicated key -> typed unsupported/invalid, nothing written. Setting a value to its current value leaves bytes identical. Invalid TOML -> typed InvalidBook, no panic. Delete a chapter whose entry has an unknown key then restore: the key survives. Dependency check: `git diff --stat Cargo.lock` shows 0 added packages; `cargo deny --locked check advisories bans licenses sources` exit 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `python3 tests/test_flatpak.py` and `tests/test_features.py` exit 0
- [ ] Unknown-key report carries counts only (NFR-09)

---

### TASK-16 — b2: item-file codec and load-report types (new modules, pure)

**Wave**: 15
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-15
**Spec refs**: FR-30, FR-28, FR-40, NFR-09, EC-07, EC-08, OQ-28
**Files in scope**: `crates/stesura-core/src/storage/item_file.rs`, `crates/stesura-core/src/storage/load_report.rs`, `crates/stesura-core/src/storage.rs`
**Agent**: rust-engineer
**Tech context**: Rust text codec for TOML-headed Markdown

**Description**:
`item_file.rs`: split and join `"+++" LF header "+++" LF [LF body]` (LF only; first closing fence wins; canonical write has exactly one blank line before the body). Decision OQ-28: a CRLF-fenced, unfenced or empty file is `MissingHeader` (no opening fence), a file with an opening fence and no closing fence is `InvalidHeader`; bytes are left untouched. `load_report.rs`: `LoadReport`, `ItemKind`, `TomlSource`, `UnknownKeys`, `DamagedItem`, `ItemDamage`, `ReportedDuplicate`, `SectionReassignment`, all `Uuid`/fieldless (re-exported from `storage`).

**Test to write first** (TDD):
```
Parse/serialise table: header+body; header only (empty body); file ending right after the closing fence; a later `+++` line stays body text; canonical write inserts exactly one blank line. Damage: 0 bytes -> MissingHeader; `+++\r\n...` -> MissingHeader; no closing fence -> InvalidHeader. Compile-time shape test: every report and `ItemDamage` type has no `String` or `PathBuf` field; Display of each new type has no path separator.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Both files documented with Rustdoc; neither module depends on `document`

---

### TASK-17 — b2: records for notes, Darlings and section data; `BookDocument` with sections and section issues

**Wave**: 16
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-16
**Spec refs**: FR-31, FR-32, FR-33, FR-37, FR-11, MR-07, MR-15
**Files in scope**: `crates/stesura-core/src/document/records.rs`, `crates/stesura-core/src/document/book.rs`, `crates/stesura-core/src/document/section_identity.rs`, `crates/stesura-core/src/storage/sidecar.rs`, `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/editing_session.rs`
**Agent**: rust-engineer
**Tech context**: Rust domain records, deterministic ordering

**Description**:
`Note { order }`, `NoteTarget::Section`, `Darling { order, origin: Option<DarlingOrigin { chapter, section, before, after }> }` (anchor removed), `SectionNote { id, card: Body }`. `BookDocument::new/assemble(chapters, notes, darlings, sections)`, `sections()`, `set_sections()`, `section_issues()` now with `orphans`; `notes()` and `darlings()` listed by `(order, id)`. Item bodies use `parse_item_body`; a typed anchor, placeholder or Marked section inside an item body is `InvalidDocument` in `new`. Existing index-file code in `sidecar.rs` is adapted mechanically (order = position, empty before/after) until it is removed two tasks later.

**Test to write first** (TDD):
```
Repeated NoteId, DarlingId or SectionNote id -> DuplicateIdentifier; no chapter or repeated chapter id -> InvalidBook; equal `order` ties break by id, identical on every call; `section_issues`: a SectionNote with no marker anywhere is in `orphans`, duplicates inside an item body are not reported, a book with no markers reports nothing; `set_sections` rejects duplicates; `placeholders()` no longer exists.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Workspace builds; sidecar-based tests still pass with the mechanical adaptation

---

### TASK-18 — b2: typed item `BookFile` kinds and the directory-level baseline `BookDir`

**Wave**: 17
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-17
**Spec refs**: FR-29, FR-36, FR-38, FR-39, FR-45, MR-11, EC-05, EC-06, EC-44, EC-48
**Files in scope**: `crates/stesura-core/src/storage/book_file.rs`, `crates/stesura-core/src/storage/baseline.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/journal/**`
**Agent**: rust-engineer
**Tech context**: Rust typed paths and directory-state baseline

**Description**:
`BookFile::{Manifest, Chapter, DeletedChapter, Section, Note, Darling}` build paths only from a kind and a validated lowercase hyphenated UUID. `BookDir::{Manuscript, Sections, Notes, Darlings}` records the sorted entry-name set excluding names starting `.tmp`; an absent folder is the empty set; after a write the sets are updated from the intent creates and removes; `Baseline` verification reports `ExternalChange` on any difference before any write. No `Loose` variant, no code names `loose/`.

**Test to write first** (TDD):
```
Path construction: valid UUID -> `sections/<uuid>.md`, `notes/<uuid>.md`, `darlings/<uuid>.md`; `../x`, a separator, uppercase, wrong length -> rejected at construction. Source search: no `Loose`, `NotesIndex`, `DarlingsIndex` variant. Baseline: each of file added, file removed, byte changed in a recorded file, file replaced by symlink or non-UTF-8, empty folder replaced by a regular file, equal-size different name set -> `ExternalChange` before any write; absent folder then still absent -> equal (no change); `.tmp*` entries ignored.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] A `loose/` folder in a book is never read, modified or deleted (test with a sentinel file)

---

### TASK-19 — b2: item headers, `items` read path with per-item failure policy, load integration, mirror removed

**Wave**: 18
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-18
**Spec refs**: FR-28, FR-30, FR-31, FR-32, FR-33, FR-39, FR-40, FR-41, FR-42, FR-43, MR-10, MR-15, EC-10, EC-35, EC-36
**Files in scope**: `crates/stesura-core/src/storage/item_headers.rs`, `crates/stesura-core/src/storage/items.rs`, `crates/stesura-core/src/storage/toml_doc.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/listing.rs`, `crates/stesura-core/src/storage/sidecar.rs`, `crates/stesura-core/src/storage/journal/**`, `crates/stesura-core/src/document/records.rs`, `docs/SPECIFICATION.md`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Rust directory enumeration, defensive file reads, TOML headers

**Description**:
`item_headers.rs`: keys per kind (MR-15): sections `schema_version`; notes `schema_version`, `order`, `target` inline table (book | chapter | section | anchor); darlings `schema_version`, `order`, optional `[origin]`. `items.rs` enumerates `sections/`, `notes/`, `darlings/`, reads each canonical `<uuid>.md` once, records name sets and bytes in the baseline, and applies MR-10: a symlink, FIFO or directory is `NotRegular`, non-UTF-8 `NotUtf8`, version other than 2 `UnsupportedVersion`; damaged items are reported, never opened for writing, and never block the book. Non-canonical names (uppercase UUID, titles, `index.toml`, `.tmp`) are ignored. `load` is split into `read_manifest`, `read_chapters`, `items::read`; `OpenedBook.markdown` mirror removed (`prose()` served from the document); `load_report()` added. Index files are no longer read. Listing stays manifest and intent only; a book with only damaged items is healthy. Update SPECIFICATION §14.2 and FILE-FORMAT.

**Test to write first** (TDD):
```
Fixtures built in a temp dir: a note, a Darling, a section file load into the model with order and target; notes of equal order list by uuid identically on every call; a note whose target chapter does not exist is listed unresolved; a symlink, a FIFO, a directory -> `NotRegular`; non-UTF-8 -> `NotUtf8`; 0 bytes -> `MissingHeader`; broken TOML -> `InvalidHeader`; version 3 -> `UnsupportedVersion`; `notes/` itself a symlink -> `unreadable_folders=[Note]`; the book still opens in each case and damaged bytes are untouched. Header failures: unknown target kind, target without id, uppercase id, non-integer order, an `id` key in a section header -> InvalidHeader. Unknown header key kept and counted. Missing `sections/` folder -> empty set, no report entry, no folder created. Listing: damaged and recoverable entries distinct, a book with damaged item files only is healthy.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Per-item damage never reaches `Library::list`
- [ ] Failing item reads are never silent: every skipped file appears in the report

---

### TASK-20 — b2: item writes through the journal; `sidecar.rs` and the index files removed

**Wave**: 19
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-19
**Spec refs**: FR-34, FR-35, FR-41, FR-46, FR-39, EC-05, EC-06, MR-18
**Files in scope**: `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/sidecar.rs`, `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/text_save.rs`, `crates/stesura-core/src/storage/journal/record.rs`, `crates/stesura-core/src/storage/journal/retained.rs`, `crates/stesura-core/src/storage/journal/append.rs`, `crates/stesura-core/src/storage/journal/deletion.rs`, `crates/stesura-core/src/storage/journal/merge_change.rs`, `crates/stesura-core/src/storage/acceptance.rs`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Rust journal intents for item-file create, rewrite, remove

**Description**:
`save_document` (and the intent builders) create, rewrite and remove `sections/`, `notes/` and `darlings/` files as ordered `FileWrite`s (create `before: None`, remove `after: None`; creations and rewrites before removals; manifest last). The first write into an absent folder creates it durably (create, fsync parent) inside the publish. A write that targets a damaged item or an unreadable folder fails with the item error and changes no file. `notes/index.toml`, `darlings/index.toml` and `sidecar.rs` are deleted with every caller. Journal kind validation rules beyond the typed kind mapping stay for wave (c).

**Test to write first** (TDD):
```
Create a note, rewrite it, remove it: after each, `load` shows the model and no `index.toml` exists; replaying the same intent twice yields identical bytes; a write targeting a damaged item returns the item error and every file is byte-identical; a write into a folder replaced by a file -> ExternalChange; creating the first section file creates `sections/` and the book reloads. Cutting text to a Darling leaves the chapter bytes unchanged (FR-33). Source search: `sidecar`, `index.toml` absent from production code.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Existing multi-file operations (append, split, merge, delete, restore, metadata) keep their observable results

---

### TASK-21 — b3: section identity wired into the text save, session persistence and sync-copy deferral

**Wave**: 20
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-20, TASK-12
**Spec refs**: FR-09, FR-12, FR-13, FR-37, MR-08, MR-12, EC-27, EC-28, EC-29, EC-33
**Files in scope**: `crates/stesura-core/src/storage/journal/text_save.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/editing_session.rs`, `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/storage/load_report.rs`
**Agent**: rust-engineer
**Tech context**: Rust save builder, session history

**Description**:
The text-save builder calls `section_identity::assign` for each changed chapter only (never at load, never on an unedited save). A reassigned duplicate whose old id has a section file gets a byte copy under the new id in the same intent. A sibling `<chapter-uuid>.sync-conflict-*` in `manuscript/` defers duplicate reassignment (bare sections are still marked); the pattern is a documented guess (OQ-32 accepted). `OpenedBook::section_reassignments()` replaced by every write; `LoadReport.chapters_with_sync_copy` filled. `EditingSession::persist_text` records `Manuscript::from_book` of the refreshed book as `after`, so Undo writes the before bytes and Redo the same ids. Limit recorded: item copies are not in Undo history (MR-12).

**Test to write first** (TDD):
```
Changed chapter with one bare break -> saved bytes contain two markers; unchanged chapter absent from the intent; duplicate with an existing section file -> intent holds the chapter rewrite plus a section-file create whose bytes equal the old file; duplicate without a file -> no create; sibling `<chapter-uuid>.sync-conflict-x` defers only duplicates; `<other-uuid>.sync-conflict-x` and `<chapter-uuid>.conflict` do not; only the saved chapter is assigned. Session: edit that adds markers, Undo, Redo -> same ids both times; a document-layer refusal leaves the session active; a storage error (including ExternalChange) sets `requires_reopen`. Load with duplicates alone writes nothing (disk bytes identical).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] A section file left without a marker after Undo is an orphan: kept and listed, never deleted

---

### TASK-22 — b4: `InvalidSidecar` becomes `InvalidItem`; error text hygiene in the core

**Wave**: 21
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-21
**Spec refs**: FR-41, NFR-09, MR-17
**Files in scope**: `crates/stesura-core/src/error.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/**`, `crates/stesura-core/src/editing_session.rs`
**Agent**: rust-engineer
**Tech context**: Rust error enum rename with exhaustive-match ripple

**Description**:
Rename `Error::InvalidSidecar` to `InvalidItem`, switch the damaged `conflicts/*/record.toml` producers to `CorruptJournal`, and drop "version 1" from the `InvalidBook` Display. No new variant, no `String` or `PathBuf` payload. The shell compile break this causes is fixed in the next wave (the workspace commit gate is at the end of group (b)).

**Test to write first** (TDD):
```
Display of every `Error` variant contains no path separator and no TOML parser text (loop over a constructed value of each). A damaged `conflicts/<id>/record.toml` -> `CorruptJournal`. A mutation targeting a damaged item -> `InvalidItem`. Source search: `InvalidSidecar` absent from `crates/stesura-core/src`.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `cargo test --locked -p stesura-core` passes; the root crate is expected not to build until TASK-23

---

### TASK-23 — b4: shell call sites, catalog msgid and golden smoke for `InvalidItem`

**Wave**: 22
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-22
**Spec refs**: FR-64, NFR-11, MR-17
**Files in scope**: `src/ui/error_text.rs`, `src/ui/library_text.rs`, `src/ui/smoke/**`, `po/**`, `tests/test_catalogs.py`, `tests/golden/smoke-en.txt`
**Agent**: gnome-app-developer
**Tech context**: GTK shell gettext call sites; no behaviour change

**Description**:
Adapt the shell only where the core API changed: `error_text.rs` handles `InvalidItem` with the new msgid ("A note, Darling or section file of this book is damaged. It was kept unchanged and nothing was changed.") and its Italian translation; the old `InvalidSidecar` msgid is removed; regenerate the catalogs with `sh po/update-pot.sh`. `library_text.rs` matches stay exhaustive with no wildcard. Update `tests/golden/smoke-en.txt` only if a smoke line changes, with the diff explained. No editor, library view or layout change.

**Test to write first** (TDD):
```
Unit test in `error_text.rs`: every `Error` variant has a non-empty message, including `InvalidItem`; no message holds a path separator. `python3 tests/test_catalogs.py` fails first (stale msgid, missing Italian), then exits 0. Smoke: `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` output equals the golden; Italian smoke `--expect-locale it` exits 0 when .mo files can be built, otherwise the limitation is recorded.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] 0 hardcoded user-visible strings added
- [ ] Canon §6.8 Feedback status surface and §6.6 Bookshelf rows are unchanged
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (here: §6.8 Feedback status surface and §6.6 Bookshelf rows stay exactly as they are; no new surface); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-24 — b4: regenerate the 25 golden books for the ADR-15 layout and review them against Pandoc

**Wave**: 22
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: yes
**Depends on**: TASK-22
**Spec refs**: FR-61, FR-58, NFR-02, NFR-07
**Files in scope**: `crates/stesura-core/tests/golden/books/**`, `crates/stesura-core/src/storage/acceptance.rs`, `crates/stesura-core/src/markdown/pandoc_oracle.rs`
**Agent**: test-writer-fixer
**Tech context**: Golden fixtures, test-only; Pandoc oracle over item-file bodies

**Description**:
Test-only. Regenerate the 25 golden books with `schema_version = 2` manifests, item files for notes, Darlings and sections, no index files, no `annotations.toml`, no first-text syntax; each book loads, saves without edits to identical bytes (FR-20) and round-trips. Extend the oracle to every item-file body. Production code is out of scope: a failure goes back to the orchestrator.

**Test to write first** (TDD):
```
Golden test over `tests/golden/books/*`: load -> save with no edits -> every file byte-identical; none contains `annotations.toml`, `index.toml`, `*** {#s-`; each item body passes the oracle; `git grep -n 'schema_version = 1' crates/stesura-core/tests/golden` is empty. Mutation: edit one golden byte in a scratch copy -> the golden test fails.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] The 25 books are synthetic and deterministic (NFR-14)

---

### TASK-25 — Commit (b): storage layout and manifest gates and local commit

**Wave**: 23
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-23, TASK-24
**Spec refs**: NFR-06, NFR-13, NFR-08, NFR-10, NFR-11, FR-67
**Files in scope**: `(git commit only)`
**Agent**: infra-ops
**Tech context**: Local gate run and git commit, no push

**Description**:
Same gate list and rules as TASK-14, plus `cargo deny --locked check advisories bans licenses sources`, `cargo doc --no-deps -p stesura-core` (no new warnings against the 18 recorded) and the Italian smoke when .mo files can be built. One local commit for wave (b). No push.

**Test to write first** (TDD):
```
All gates of TASK-14 exit 0; `git diff --stat HEAD~1 -- Cargo.lock` shows 0 added packages; `cargo tree -p stesura-core --no-default-features | grep -ci -E 'gtk|gio|glib|adwaita'` prints 0; `wc -l crates/stesura-core/src/storage.rs` at most 1,333.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] Commit message names FR-26..FR-43, FR-61 (books), FR-64

---

### TASK-26 — c1: journal intent validation for item writes, `state_after` for items, stale `dead_code` removed

**Wave**: 24
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-25
**Spec refs**: FR-44, FR-45, FR-46, FR-47, FR-48, MR-18, EC-39, EC-44
**Files in scope**: `crates/stesura-core/src/storage/journal/record.rs`, `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/text_save.rs`, `crates/stesura-core/src/storage/journal/engine_tests.rs`, `crates/stesura-core/src/storage/journal/tests.rs`, `docs/FILE-FORMAT.md`, `docs/SPECIFICATION.md`
**Agent**: rust-engineer
**Tech context**: Rust strict wire-format validation (private, schema_version 2)

**Description**:
Intent validation (strict, `deny_unknown_fields` kept, MR-16): operation tags `text | document | append | split | merge | delete | restore | metadata`; `text` holds chapter rewrites only; `document` holds chapter rewrites plus item creates, rewrites and removes and never the manifest; the manifest write is last when present; kinds are `manifest | chapter | deleted-chapter | section | note | darling` only; paths equal the book layout; no repeated destination; every write has `before` or `after`. `state_after` rebuilds item records from creates, rewrites and removes. Remove stale `#[allow(dead_code)]` in the journal. A pending first-text intent naming a removed kind is `CorruptJournal`, kept and never replayed.

**Test to write first** (TDD):
```
Table, each expecting `CorruptJournal` with nothing written: manifest not last; kind `annotations`, `notes-index`, `darlings-index`; `text` with an item write; `document` with a manifest write; file id `../x` or uppercase; path not equal to the layout; repeated destination; write with neither before nor after; unknown field; schema_version 1 or 3. Accepts: each operation with its legal writes. `state_after`: create over a file recorded present and remove of a file recorded absent are flagged corrupt. Replay of an item create/rewrite/remove intent N times gives the same final bytes. Pending intent blocks load and mutation (FR-47).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `grep -n "allow(dead_code)" ${CS}/storage/journal` returns only items with a recorded reason

---

### TASK-27 — c2: recovery treats non-regular, symlinked and non-UTF-8 destinations and mid-publish divergence as keep-both

**Wave**: 25
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-26
**Spec refs**: FR-51, FR-52, FR-53, FR-54, FR-55, FR-56, FR-57, MR-19, EC-40, EC-41, EC-42, EC-49, EC-50, OQ-31
**Files in scope**: `crates/stesura-core/src/storage/journal/replay.rs`, `crates/stesura-core/src/storage/journal/retained.rs`, `crates/stesura-core/src/storage/journal.rs`, `crates/stesura-core/src/storage/journal/tests.rs`, `crates/stesura-core/src/storage/journal/switchover_tests.rs`, `docs/FILE-FORMAT.md`
**Agent**: rust-engineer
**Tech context**: Rust crash recovery, filesystem edge cases

**Description**:
Classify each destination: old bytes pending, new bytes applied, anything else diverged; a symlink (file or parent), directory, FIFO or non-UTF-8 file is diverged and never read through. A divergence found while publishing stops publishing, reclassifies every write (those already published read as applied) and runs the retention path: on-disk files stay, intended bytes go to `conflicts/<intent-uuid>/` with `record.toml` last, the intent is cleared, the outcome is `KeptBoth { retained }`. Decision OQ-31: a diverged removal retains nothing and leaves the file (an explicit exception to FR-51, recorded in the docs). A `conflicts/` that is not a real directory fails recovery with `CorruptJournal` and keeps the intent. Orphan `.tmp*` files are ignored.

**Test to write first** (TDD):
```
Destination matrix, each recovered without error: symlink, symlinked parent, directory, FIFO, non-UTF-8 -> KeptBoth, on-disk bytes unchanged, intended bytes retained. Four-write intent diverging before write 3: 1 and 2 applied, 3 diverged, 4 pending, publish stops, `KeptBoth{retained:2}`; an interrupted second recovery converges to the same state. Diverged removal retains nothing. `conflicts/` as symlink or regular file -> CorruptJournal, nothing written, intent kept, book still RecoveryPending. Identical retained bytes are reused (no clobber); a directory without `record.toml` is skipped by `retained_copies`; no later operation deletes a retained copy. A stale `.tmp` file does not affect load or list.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] `ExternalChange` stays distinct from every recovery outcome (FR-56)

---

### TASK-28 — c3: section-aware split and merge

**Wave**: 26
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-27, TASK-12
**Spec refs**: FR-48, MR-20, EC-32
**Files in scope**: `crates/stesura-core/src/storage/journal/deletion.rs`, `crates/stesura-core/src/storage/journal/merge_change.rs`, `crates/stesura-core/src/storage/journal/deletion/tests.rs`, `crates/stesura-core/src/storage/journal/merge_change/tests.rs`, `crates/stesura-core/src/manuscript.rs`
**Agent**: rust-engineer
**Tech context**: Rust structural operations over the section model

**Description**:
Split inside a section: first chapter keeps the id; the new chapter first section gets a fresh marker when the new chapter holds a break, unmarked otherwise. Split exactly at a break: the break mark becomes the new chapter `first_section` and the break is removed. Merge: if the second chapter first section is marked, insert `SectionBreak(that mark)` at the join, else insert nothing. Revert restores stored before-texts. Chapters without markers keep their current results.

**Test to write first** (TDD):
```
Split cases: inside a section with no later break (new chapter unmarked); inside a section with a later break (new chapter marked); exactly at a break (mark moves, break removed). Merge: marked second chapter -> visible text equals concatenation plus one U+FFFC at the join and the identity survives; unmarked -> no break inserted. Split then merge restores visible text (plus the join U+FFFC when the second chapter was marked). Revert after each returns the before bytes byte for byte. Pre-rework split and merge tests on marker-free chapters pass unchanged.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)

---

### TASK-29 — c4: fault points and fault-matrix rows for item operations, with a completeness check

**Wave**: 27
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-28
**Spec refs**: FR-49, FR-50, FR-63, NFR-01, OQ-34
**Files in scope**: `crates/stesura-core/src/storage/journal/fault.rs`, `crates/stesura-core/src/storage/journal/fault_matrix.rs`, `crates/stesura-core/src/storage/journal.rs`
**Agent**: rust-engineer
**Tech context**: Fault injection matrix over journal steps

**Description**:
Every operation, including item create, rewrite and remove, declares one stage point, two per write and one per clear; the matrix enumerates every (operation, step) pair and for each failure point asserts: recovery returns a book that loads, every word flushed before the failure is present, and a second recovery is a no-op. Add an automated completeness check: the matrix fails when a pair is missing or when an operation is added without rows.

**Test to write first** (TDD):
```
Matrix test: for each operation tag and each numbered step inject the fault, run `recover_pending`, then `load`, then compare words against the expected set; assert `NothingPending` on the second recovery. Completeness test: derive the expected (operation, step) pairs from the operation list and the write counts, and assert the matrix covers exactly that set. Scratch mutation (recorded for the close task, OQ-34): delete one pair from the matrix -> completeness test fails.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] 100% of (operation type, journal step) pairs including item-file operations pass

---

### TASK-30 — c5: core `fixture` helper `stage_pending_text_save`

**Wave**: 28
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-29
**Spec refs**: FR-65, MR-21
**Files in scope**: `crates/stesura-core/src/storage/fixture.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/Cargo.toml`
**Agent**: rust-engineer
**Tech context**: Rust test-support module behind the `fixture` feature

**Description**:
Under feature `fixture` only: `stage_pending_text_save(library, book, chapter, after_prose) -> Result<()>` builds the intent with the real builder and stops after it is durable, as a fault at the first publish step would. Errors are those of `save_document` before publishing. Decision (MR-21 Should): implemented, so the shell holds no hand-written intent.

**Test to write first** (TDD):
```
With the feature: stage, then `has_pending_save` is true and `recover_pending` returns Replayed and the chapter holds `after_prose`; stale baseline -> ExternalChange and nothing staged. Default build: `cargo build --locked -p stesura-core --no-default-features` compiles and a source/feature test shows the function is absent without the feature.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] The Cargo feature graph is unchanged except the existing `fixture` forwarding (`python3 tests/test_features.py` exits 0)

---

### TASK-31 — c5: shell smoke stages its pending intent through the fixture helper

**Wave**: 29
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-30
**Spec refs**: FR-64, FR-65, MR-21
**Files in scope**: `src/ui/smoke/failure.rs`, `src/ui/smoke/recovery.rs`, `src/ui/smoke.rs`, `Cargo.toml`
**Agent**: gnome-app-developer
**Tech context**: GTK smoke scenarios, cfg(feature = "fixture")

**Description**:
`src/ui/smoke/failure.rs` stops hand-writing intent TOML and calls `stesura_core::storage::fixture::stage_pending_text_save` under `cfg(feature = "fixture")`. The default smoke golden loses only the lines that need staging, listed in the commit message; the fixture-feature smoke output is captured for the next task. No behaviour change in the application.

**Test to write first** (TDD):
```
Source search first (fails): `grep -n "schema_version = 2" src/ui/smoke/failure.rs` must be empty and `stage_pending_text_save` present. Then `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (default features) equals the reduced golden, and `cargo run --locked -p stesura --features fixture -- --smoke` exits 0 and prints the staged-recovery lines.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0 (workspace builds, so the commit gate is never the first time it is checked)
- [ ] Application behaviour and strings unchanged; 0 new catalog entries
- [ ] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (here: §6.8 Feedback status surface and §6.6 Bookshelf rows stay exactly as they are; no new surface); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-32 — c5: CI fixture smoke step and golden files

**Wave**: 30
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-31
**Spec refs**: FR-65, MR-21, NFR-04
**Files in scope**: `.github/workflows/application.yml`, `tests/golden/smoke-en.txt`, `tests/golden/smoke-en-fixture.txt`, `tests/test_packaging.py`
**Agent**: infra-ops
**Tech context**: GitHub Actions workflow, golden stdout diff

**Description**:
Add the step "Application smoke, fixture feature" that diffs stdout against `tests/golden/smoke-en-fixture.txt` (produced by running the fixture smoke locally); keep the default golden consistent with TASK-31. Contract test pins both golden names to the workflow steps.

**Test to write first** (TDD):
```
Extend `tests/test_packaging.py` first: workflow contains a step running the smoke with `--features fixture` that diffs `tests/golden/smoke-en-fixture.txt`, and both golden files exist (fails). Then add the step and golden until the test and the local `diff` of both smokes exit 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] Nothing is pushed or dispatched; CI execution remains pending (NFR-13)

---

### TASK-33 — Commit (c): journal and recovery gates and local commit

**Wave**: 31
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-32
**Spec refs**: NFR-06, NFR-13, FR-44, FR-57, FR-67
**Files in scope**: `(git commit only)`
**Agent**: infra-ops
**Tech context**: Local gate run and git commit, no push

**Description**:
Same gate list as TASK-25 plus the fixture-feature smoke diff and `python3 tests/keyboard_smoke.py` under xvfb. One local commit for wave (c). No push.

**Test to write first** (TDD):
```
All gates of TASK-14 and TASK-25 exit 0; `cargo test --locked --workspace --all-features` exits 0; both smoke diffs empty.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] Commit message names FR-44..FR-57 and FR-65

---

### TASK-34 — Close: full local gates on a clean tree, measured test count, raised floor, release timing

**Wave**: 32
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-33
**Spec refs**: NFR-04, NFR-05, NFR-06, NFR-12, OQ-36
**Files in scope**: `.github/workflows/application.yml`, `tests/test_packaging.py`
**Agent**: infra-ops
**Tech context**: Gate execution, counted-test floor in CI workflow

**Description**:
Run every AGENTS.md §5 gate on a clean tree, record the measured `stesura-core` test count (ignored must be 0), and raise the counted floor in `application.yml` from 428 to that measured number (never lowered). Run the NFR-05 timing on the release profile (`cargo test --release --locked -p stesura-core performance`) and record hardware and result (decision OQ-36: local only). Report `cargo doc --no-deps -p stesura-core` warnings against the 18 recorded.

**Test to write first** (TDD):
```
Add to `tests/test_packaging.py` first: the floor in the workflow equals a value >= the measured count recorded in a one-line file `$SCRATCH/core-count.txt` produced by the run (fails at 428). Then edit the floor. Counted log: passed >= floor, ignored = 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] `cargo doc` shows 0 new warnings
- [ ] Release timing for the 150,000-word, 100-chapter fixture is at most 500 ms or the miss is reported, not hidden

---

### TASK-35 — Close: MC-01 and MC-02 evidence and the `DEVELOPMENT.md` checkpoint (CI pending)

**Wave**: 33
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-34
**Spec refs**: FR-62, FR-63, FR-67, NFR-07, NFR-13, OQ-30, OQ-34, OQ-35
**Files in scope**: `DEVELOPMENT.md`, `docs/SPECIFICATION.md`, `docs/FILE-FORMAT.md`, `docs/references/pandoc.md`
**Agent**: rust-engineer
**Tech context**: Evidence collection and documentation; no production code

**Description**:
Run the MC-01 laws and goldens and the MC-02 fault matrix on the local candidate SHA, plus the two manual scratch-mutation proofs (drop the bold mark in a scratch copy; remove one matrix pair) and record command, failing output and SHA (OQ-34). Write the `DEVELOPMENT.md` checkpoint: requirement IDs, changes, local evidence with the SHA, the 431-test accounting table (kept, retargeted, deleted with reason), decisions OQ-28 to OQ-36, the Undo limit of MR-12, hardware and NFR-05 result, and exact-SHA CI, the Flatpak dispatch and OQ-30 end-to-end items marked PENDING (not passed) until the owner authorizes push. Confirm SPECIFICATION §14.1/§14.2, FILE-FORMAT.md and pandoc.md match the code (FR-67).

**Test to write first** (TDD):
```
Checks first (fail before the checkpoint exists): `grep -c 'PENDING' DEVELOPMENT.md` >= 3 in the new checkpoint; the checkpoint contains the candidate SHA that `git rev-parse HEAD` printed at evidence time; every one of the 431 baseline tests appears in the accounting table (script compares against `cargo test -- --list` of `467ab0a`); `cargo test --locked -p stesura-core markdown::properties storage::journal::fault_matrix` exits 0 on the recorded SHA.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] No statement of CI success; no UAT or release-readiness claim

---

### TASK-36 — Close: checkpoint commit, re-run gates at the final SHA, final report inputs

**Wave**: 34
**Status**: archived
**Archived-date**: 2026-12-23
**Parallel**: no
**Depends on**: TASK-35
**Spec refs**: NFR-13, FR-62, FR-63
**Files in scope**: `(git commit only)`
**Agent**: infra-ops
**Tech context**: Local gate run and git commit, no push

**Description**:
Commit the floor change and the checkpoint (docs-only relative to the evidence SHA), then re-run the fast gates and the MC-01/MC-02 test commands at the final HEAD and record the final SHA. The branch stays unpushed and no PR is opened until the owner authorizes (NFR-13).

**Test to write first** (TDD):
```
`git status --porcelain` empty; `git rev-parse HEAD` printed; gates of TASK-33 exit 0 at that SHA; `git log --oneline 467ab0a..HEAD` lists exactly the 3 wave commits plus the checkpoint commit; `git ls-remote origin feature/m4-rework-adr15` is empty (nothing pushed).
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [ ] Implementation makes the test pass
- [ ] No regressions in existing tests; `cargo test --locked -p stesura-core`, `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` exit 0
- [ ] Report to the owner: executed gates, pending CI, pending Flatpak dispatch, push authorization requested

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list.
7. Pure TDD by one agent per task: the failing test is observed before the implementation; the report distinguishes authored from executed tests and never claims an unobserved red or green result (AGENTS.md section 2).
8. Every task leaves `cargo build --locked --workspace` working before the next wave starts, except TASK-22, whose only allowed breakage (the shell call sites) is closed by TASK-23 in the next wave.
9. The commit tasks (TASK-14, 25, 33, 36) are the only places a git commit is made. Each re-reads HEAD first; none pushes, opens a PR, dispatches a workflow or force-updates anything (spec NFR-13, AGENTS.md section 4). A failing gate goes back to the owning task; no assertion, lint or CI check is weakened to get green.
10. Test integrity (NFR-07): a pre-rework test is kept, retargeted with an equal or stronger assertion, or deleted with a reason; each such change is listed for the TASK-35 accounting table.
11. Documents named by FR-67 change in the same group as the code that changes the contract (tasks list the doc files in scope). `DEVELOPMENT.md` changes only in TASK-35.
12. TASK-13 and TASK-24 are test-only: a failing law or golden is reported to the orchestrator and fixed by the owning production task, not patched in the test task.
13. Exact-SHA CI, the Flatpak workflow dispatch and the end-to-end execution of the Pandoc install step stay PENDING until the owner authorizes push (OQ-30). They are never recorded as passed.

---

## 6. Plan Changes

Decisions taken at planning time (spec open questions marked for the planner), recorded before any work starts:

- 2026-12-22 | plan | added | Decision OQ-36: NFR-05 (500 ms, 150,000 words, 100 chapters) is asserted only under `cfg(not(debug_assertions))` and only by the local release run in TASK-34; CI does not assert it (shared runners flake). TASK-13 prints the time; hardware and result go to the checkpoint.
- 2026-12-22 | TASK-16 | added | Decision OQ-28: a CRLF-fenced, unfenced or empty item file is `MissingHeader`; an opening fence without a closing fence is `InvalidHeader`. Bytes untouched in both.
- 2026-12-22 | TASK-04 | added | Decision OQ-29: an edit that would leave adjacent same-mark siblings, or a shape the parser would not read back, is refused with `ProtectedContent` and the document stays unchanged; normalisation is deferred to M5.
- 2026-12-22 | TASK-02, TASK-35 | added | OQ-30 and OQ-33: the end-to-end proof of FR-59 and NFR-04 stays PENDING; locally the plan has the static pin contract test, the environment-check oracle tests and a real Pandoc 3.15 run. Because FR-60 passes silently without `CI`, the workflow never sets or unsets `CI` (contract test) and a guard step fails when the log shows "conformance check not performed".
- 2026-12-22 | TASK-27 | added | Decision OQ-31: a diverged removal retains nothing and leaves the file; this is an explicit exception to FR-51 and is recorded in FILE-FORMAT.md.
- 2026-12-22 | TASK-21 | added | Decision OQ-32: the sync-conflict prefix `<chapter-uuid>.sync-conflict-` is accepted as a documented guess; other names do not defer reassignment; revisit with STO-11.
- 2026-12-22 | TASK-29, TASK-35 | added | Decision OQ-34: the hand-injected defect proofs (drop the bold mark; remove one matrix pair) are manual scratch runs recorded as command, failing output and SHA; the matrix completeness check and the generator non-vacuity check are automated.
- 2026-12-22 | plan | added | Decision OQ-35: no script that ties source changes to document changes is added (out of scope); FR-67 is checked by diff review in each commit task.
- 2026-12-22 | plan | changed | Deviation from spec §4.0 commit granularity: the spec lists commits a1..a5, b1..b4, c1..c5. At the owner's direction the plan makes three group commits (TASK-14, TASK-25, TASK-33) plus a checkpoint commit (TASK-36). Each task still leaves the workspace building (rule 8), so every commit builds (MR-01); only the finer bisect points are lost.
- 2026-12-22 | plan | changed | Execution waves are finer than the spec's three (34 vs 3), because Rust tasks of one crate cannot run concurrently in one worktree (see section 1). Commit tasks are separate tasks in their own wave, not a step inside the last implementing task.
- 2026-12-22 | TASK-14, 25, 33, 34, 36 | added | Agent: infra-ops runs gates and commits (no roster agent is dedicated to it); none of these tasks edits source files, except TASK-34 (CI floor and its contract test). No task uses general-purpose.
- 2026-12-22 | TASK-13, TASK-24 | added | Agent: test-writer-fixer, because both are test-only (laws, goldens, oracle); production fixes they expose go to rust-engineer tasks.
- 2026-12-22 | TASK-23, TASK-31 | added | UI-touch predicate matched "when in doubt" (GTK shell Rust under `src/ui`): both carry the UI compliance bullet. Canon exists at `docs/canon/ui-design-bible.md`; no new surface, so no canon gap is expected.
- 2026-12-22 | TASK-30, TASK-31 | added | The MR-21 "Should" (FR-65) is kept: the fixture helper and the shell smoke change are planned. Dropping it later means removing TASK-30 to TASK-32 and logging it here.
- 2026-12-22 | plan | added | Spec OQ-27 (no spec canon, so no Spec Impact delta) and the lack of a help root (no help-update wave) are carried forward as owner decisions, not plan tasks.
- 2026-12-22 | TASK-35 | added | The evidence SHA is the HEAD of the last code commit; the checkpoint commit (TASK-36) is docs and CI-floor only, and the gates are re-run at the final SHA, which the final report states.
- 2026-12-22 | TASK-13a | added | Unplanned fix found by TASK-13's new laws: `inline.rs` read any `[^...]` as a footnote reference even when the label holds whitespace, so `[^ x]{.underline}` did not round-trip (4 property tests red). Assigned to rust-engineer, scope `crates/stesura-core/src/markdown/inline.rs` only. Observation to settle in TASK-24 or the close wave: `Body::is_plain_prose` is false for an italic-only paragraph while spec §7 says true.
- 2026-12-22 | TASK-25a | added | Unplanned doc-only fix: `cargo doc --no-deps -p stesura-core` went from 18 warnings on main to 22 (3 from group (a), 1 new in group (b): `Manifest::parse` links to private `Manifest::render`). Assigned to rust-engineer; doc comments only, no code change. cargo-deny and the Italian smoke cannot run on this host (no cargo-deny, no it_IT locale): left to CI, recorded as not executed.
- 2026-12-23 | TASK-30 | deviation accepted | Edited `storage/journal.rs` (out of scope): a small feature-gated `Library` method, because the builder, validator and stage functions are `pub(super)` inside the journal module and the fixture module cannot reach them.


