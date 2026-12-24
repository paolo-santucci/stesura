> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] M3 Risk experiments decided (sheets, Typst and spelling, IME and accessible text)

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 3
```

**Date**: 2026-12-20
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-21
**Spec ref**: `docs/specs/sp-20261220-m3-risk-experiments-spec.md`

---

## 1. Context

This plan implements milestone M3 of the Stesura 1.0 long plan: three time-boxed, throwaway experiments with written pass/fail verdicts (MC-01 chapter sheets on `GtkTextView`, MC-02 Typst PDF and Italian spell check inside the offline Flatpak, MC-03 IME and accessible text for a custom widget), see the [spec](../specs/sp-20261220-m3-risk-experiments-spec.md). Each experiment is its own Cargo project under `spikes/` (AD-01) with its own workflow; none touches `src/` or `crates/stesura-core`. FR and NFR IDs are the spec-local ones. Because the Cargo projects have separate target directories, wave-1 and wave-2 Rust tasks of different spikes can compile in parallel; tasks inside one spike are split by file and made parallel only through stub modules created by the spike's first task. To keep conflicts with the concurrent M2 run (src/ui*, catalogs, application workflow, Cargo.toml) minimal, every edit to shared files (root `Cargo.toml` exclude, `DEVELOPMENT.md`, LP plan §8) is in one late task (TASK-23). `STATUS.yaml` is not touched. No §6.2 or §6.3 in the spec, so there is no help-update wave.

**Spec gaps**: none blocking. Notes: (1) OQ-17, spec FR-28 "spike imports a production module" is read as allowing the read-only path dependency of (a) on `stesura-core`; owner confirmation pending. (2) Spikes carry their own `[workspace]` table so they build before the root `exclude` edit lands (TASK-23); see §6. (3) Manual evidence (IBus, Orca, GNOME 50 Wayland) cannot be produced by automation; verdict rows stay "not tested" unless a named person performs them. (4) CI run links need a pushed draft PR, which needs owner authorization (AGENTS.md section 4).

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
    T04 --> T07
    T04 --> T08
    T03 --> T09
    T05 --> T10
    T09 --> T11
    T09 --> T12
    T09 --> T13
    T02 --> T13
    T10 --> T14
    T10 --> T15
    T02 --> T15
    T06 --> T16
    T07 --> T16
    T08 --> T16
    T11 --> T17
    T12 --> T17
    T13 --> T17
    T16 --> T18
    T14 --> T19
    T15 --> T19
    T17 --> T20
    T01 --> T20
    T18 --> T21
    T01 --> T21
    T19 --> T22
    T01 --> T22
    T20 --> T23
    T21 --> T23
    T22 --> T23
    T23 --> T24
```

---

## 3. Execution Waves

### Wave 1 — Foundations: shared tooling, spike skeletons, GTK-free cores, probe manifest

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-01 | Verdict linter, evidence schema and verdict template | ✓ | — |
| TASK-02 | AT-SPI readback driver | ✓ | — |
| TASK-03 | (a) chapter-sheets project skeleton and GTK-free library | ✓ | — |
| TASK-04 | (b) publish-offline project skeleton and Typst process export | ✓ | — |
| TASK-05 | (c) text-input-a11y project skeleton and text_model | ✓ | — |
| TASK-06 | (b) PublishProbe Flatpak manifest, vendoring script and manifest contract test | ✓ | — |

### Wave 2 — GTK widgets, spelling, CLI wiring (distinct files per spike)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-07 | (b) Italian spell check module and fixtures | ✓ | TASK-04 |
| TASK-08 | (b) net-check, CLI wiring and Typst fixtures | ✓ | TASK-04 |
| TASK-09 | (a) ChapterSheetView, below-text sheet layer and title overlays | ✓ | TASK-03 |
| TASK-10 | (c) ProbeTextWidget with injected IM context, inline preedit and surrounding text | ✓ | TASK-05 |

### Wave 3 — Checks, guards, AccessibleText, sandbox smoke

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-11 | (a) BoundaryGuard and boundary-edits check | ✓ | TASK-09 |
| TASK-12 | (a) alignment checks: scroll, resize, zoom, empty-trailing, large, titles | ✓ | TASK-09 |
| TASK-13 | (a) latency, dead-key IME and AT-SPI probe modes | ✓ | TASK-09, TASK-02 |
| TASK-14 | (c) ScriptedImContext and preedit, surrounding, dead-key checks | ✓ | TASK-10 |
| TASK-15 | (c) AccessibleText implementation and AT-SPI probe | ✓ | TASK-10, TASK-02 |
| TASK-16 | (b) sandbox build and smoke script | ✓ | TASK-06, TASK-07, TASK-08 |

### Wave 4 — Workflows

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-17 | (a) chapter-sheets workflow | ✓ | TASK-11, TASK-12, TASK-13 |
| TASK-18 | (b) publish-offline workflow | ✓ | TASK-16 |
| TASK-19 | (c) text-input-a11y workflow | ✓ | TASK-14, TASK-15 |

### Wave 5 — Run suites and write verdicts (ADRs conditional)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-20 | (a) run the suite, write VERDICT.md, canon gaps and conditional ADR | ✓ | TASK-17, TASK-01 |
| TASK-21 | (b) write VERDICT.md with Typst mode and spell checker record | ✓ | TASK-18, TASK-01 |
| TASK-22 | (c) run the suite, write VERDICT.md, conditional alternative ADR | ✓ | TASK-19, TASK-01 |

### Wave 6 — Integration of shared files

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-23 | Integration of shared files: root exclude list, DEVELOPMENT.md checkpoint, plan section 8 | — | TASK-20, TASK-21, TASK-22 |

### Wave 7 — Final guards

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-24 | Final guards: diff guard, evidence lint, core gates | — | TASK-23 |

---

## 4. Tasks

### TASK-01 — Verdict linter, evidence schema and verdict template

**Wave**: 1
**Status**: [x]
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-12, FR-26, FR-27, FR-29, NFR-05
**Files in scope**: `spikes/m3-common/verdict_lint.py`, `spikes/m3-common/test_verdict_lint.py`, `spikes/m3-common/evidence_schema.json`, `spikes/m3-common/test_evidence_schema.py`, `spikes/m3-common/VERDICT.template.md`
**Agent**: test-writer-fixer
**Tech context**: Python tooling, JSON Schema, Markdown table parsing

**Description**:
Create the shared evidence tooling of §5.1.5 and §5.2.1/5.2.2 of the spec. `verdict_lint.py --experiment a|b|c [--final]` validates a VERDICT.md header (time box, stop rule, "Stop rule hit" with reason when yes), the criterion table (every ID of §5.2.3 exactly once; Kind in automated/manual/not tested; Result in pass/fail/not tested; manual rows need performer, date and session), rejects 2026-12-07 citations in the Evidence column, and with `--final` the outcome rules of §5.2.2. `evidence_schema.json` validates EvidenceRecord lines. The template starts every criterion as `not tested` and outcome PENDING. Out of scope: the real verdicts (TASK-20 to 22).

**Test to write first** (TDD):
```
Given a complete valid VERDICT.md for each experiment -> exit 0.
Given a missing header field, duplicated criterion ID, missing criterion ID, Kind "not tested" with Result "pass", Result "maybe" -> each exits 1 naming the row.
Given Evidence cell "see RESULTS.md 2026-12-07" -> rejected. Given a manual row with no performer -> rejected.
--final: outcome PENDING -> violation; PASS with B-EXPORT "not tested" -> violation; PASS with A-ORCA-MANUAL "not tested" and Notes stating path and reason -> accepted; ALTERNATIVE without linked ADR "Status: Approved" -> violation.
Schema: record with result pass, kind automated and all environment fields validates; result "not tested" with kind manual, detail over 200 chars, unknown backend -> rejected.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Template parses as outcome PENDING and fails `--final`
- [x] `python3 -I -m unittest` over both test files passes

---

### TASK-02 — AT-SPI readback driver

**Wave**: 1
**Status**: [x]
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-10, FR-25, NFR-04, NFR-05
**Files in scope**: `spikes/m3-common/atspi_readback.py`, `spikes/m3-common/test_atspi_readback.py`
**Agent**: test-writer-fixer
**Tech context**: AT-SPI (gi.repository.Atspi), subprocess line protocol over stdin/stdout, dbus-run-session

**Description**:
Python driver shared by (a) and (c). It starts the app with `--a11y-probe`, reads "ready step k expected-caret text-length" lines, calls Text.get_text / get_caret_offset (and selection) through Atspi on the widget, compares with the expected values and answers on stdin for the next step. Exit 0 only with zero mismatches over at least 10 sampled offsets including accented letters, a combining sequence and an astral emoji; exit 1 on a mismatch; exit 69 when the registry is unreachable after at most 10 s (never a pass).

**Test to write first** (TDD):
```
Stub app printing 12 steps (incl. "è", "e"+U+0301, "🌱") and a fake Atspi layer returning matching values -> mismatches 0, exit 0.
Same with one injected caret off-by-one -> exit 1 naming the step.
Fake Atspi registry that never answers -> exit 69 within 10 s, no "pass" printed.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Output lines are EvidenceRecord JSON accepted by the TASK-01 schema when that task is merged (checked in TASK-24)

---

### TASK-03 — (a) chapter-sheets project skeleton and GTK-free library

**Wave**: 1
**Status**: [x]
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-01, FR-02, FR-04, FR-06, FR-07, FR-08, NFR-01, NFR-07
**Files in scope**: `spikes/chapter-sheets/Cargo.toml`, `spikes/chapter-sheets/Cargo.lock`, `spikes/chapter-sheets/rust-toolchain.toml` (only if needed), `spikes/chapter-sheets/src/lib.rs`, `spikes/chapter-sheets/src/fixture.rs`, `spikes/chapter-sheets/src/sheet_geometry.rs`, `spikes/chapter-sheets/src/pixel_oracle.rs`, `spikes/chapter-sheets/src/latency_stats.rs`
**Agent**: rust-engineer
**Tech context**: Rust library, deterministic synthetic fixtures, path dependency on stesura-core (read-only)

**Description**:
New Cargo project, own `[workspace]` table so it builds without the root `exclude` edit (root edit is TASK-23). Feature `gui` (off in tests) pins gtk4 0.11 with `v4_22` and libadwaita 0.9 with `v1_9`; `stesura-core` is a read-only path dependency. Implement `fixture`, `sheet_geometry`, `pixel_oracle`, `latency_stats` exactly as the §5.1.2 signatures. No `rand` dependency (xorshift).

**Test to write first** (TDD):
```
fixture::book(1): 100 chapters, exactly 150_000 words, chapter 37 and last chapter empty, Manuscript::new accepts them, titles contain accents, «» and 🌱 and no title text appears in any chapter; same seed twice byte-identical, different seeds differ.
sheet_geometry::sheet_rect at zoom 1.0, width above page.width+48: top = first.top - head_above - pad_top (hand-computed numbers asserted); zoom steps 0.5..2.0 scale all lengths; zoom 0.4 and 2.1 clamp; width below page.width+48 gives pad_x 24; empty chapter gives positive height not overlapping neighbours.
pixel_oracle::observe on a synthetic RGBA buffer with 3 sheets returns exact rows; no sheet colour -> NoSheetFound; ink outside sheet -> InkOutsideSheet{row}; short buffer -> UnevenBuffer; an edge off by 2 px reports 2.
latency_stats::summarise 1..=100 ms -> p50 50, p95 95, max 100; empty -> None; unsorted == sorted.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `cargo +stable test --locked --no-default-features` passes in the spike directory; `Cargo.lock` committed
- [x] Floor gate: building with `gui` against GTK < 4.22 exits 69 at runtime check (stub in `lib.rs`, used by TASK-09)

---

### TASK-04 — (b) publish-offline project skeleton and Typst process export

**Wave**: 1
**Status**: [x]
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-14, FR-15, FR-16, FR-17, FR-21, NFR-02, NFR-06
**Files in scope**: `spikes/publish-offline/Cargo.toml`, `spikes/publish-offline/Cargo.lock`, `spikes/publish-offline/src/lib.rs`, `spikes/publish-offline/src/main.rs` (dispatcher with stub modes returning exit 64), `spikes/publish-offline/src/typst_process.rs`, stub files `spikes/publish-offline/src/spelling.rs` and `spikes/publish-offline/src/net_check.rs` (types and signatures only)
**Agent**: rust-engineer
**Tech context**: Rust std::process, timeouts, cancel flag, atomic publish by hard link, fake executables in tests

**Description**:
Create the GTK-free binary crate `stesura-publish-probe` (own `[workspace]`, dependency `spellbook` declared, lockfile committed). Implement `typst_process::{ExportRequest, CancelFlag, ExportReport, ExportError, export_pdf, typst_version}` per §5.1.3: absolute Typst path, `--ignore-system-fonts`, `--root` = source parent, cleared environment, timeout, cancel, temp file in destination directory, "%PDF-" check, fsync, hard-link publish that fails if the destination exists, temp removed on every path. Add stub `spelling` and `net_check` modules with the final signatures so TASK-07 and TASK-08 can work in parallel on distinct files.

**Test to write first** (TDD):
```
Fake Typst shell script writing "%PDF-1.7": Ok, bytes>0, no temp left. Fake records argv: has --ignore-system-fonts, --root = source parent, one --font-dir each; run with empty env.
Destination exists -> DestinationExists, spawn marker absent, sha256 unchanged. Missing and non-executable typst -> TypstNotFound.
Exit 1 with 10 KiB stderr -> TypstFailed{code:Some(1)} tail <= 4 KiB, last bytes kept. Output "not a pdf" -> InvalidOutput. Sleep 30 s with 200 ms timeout -> TimedOut within 2 s, child reaped. Cancel at 100 ms -> Cancelled; flag pre-set -> Cancelled without spawn.
Two threads, same destination, 20 repeats: exactly one Ok, one DestinationExists, file valid. Read-only directory -> Io{path}. typst_version of fake "typst 0.13.1 (hash)" returns it.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `cargo +stable test --locked` passes in the spike directory

---

### TASK-05 — (c) text-input-a11y project skeleton and text_model

**Wave**: 1
**Status**: [x]
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-24, FR-25, NFR-04, NFR-07
**Files in scope**: `spikes/text-input-a11y/Cargo.toml`, `spikes/text-input-a11y/Cargo.lock`, `spikes/text-input-a11y/src/lib.rs`, `spikes/text-input-a11y/src/text_model.rs`, `spikes/text-input-a11y/src/main.rs` (dispatcher with stub modes returning exit 64), stub `spikes/text-input-a11y/src/widget.rs`
**Agent**: rust-engineer
**Tech context**: Rust, Unicode scalar vs UTF-8 byte offsets, GTK surrounding-text conventions

**Description**:
New Cargo project (own `[workspace]`, `gui` feature pins gtk4 0.11 v4_22 and libadwaita 0.9 v1_9). Implement GTK-free `text_model::TextModel` and the conversions `scalar_to_byte` / `byte_to_scalar` per §5.1.4. Dispatcher exits 64 for unknown flags and for modes whose module is still a stub; `widget.rs` is a placeholder for TASK-10.

**Test to write first** (TDD):
```
insert_at_caret "è", "e\u{301}", "🌱" advances caret 1, 2, 1 and returns the scalar range; "" changes nothing.
set_caret(len) ok; set_caret(len+1) -> OutOfRange{offset,len}, state unchanged; extend=true keeps anchor.
surrounding() for "aè🌱b" caret after "è" -> (text, 3, 3); with selection distinct bytes; empty -> ("",0,0).
delete_surrounding(-1,2) over "aè🌱b" removes expected range, outside text byte-identical; offset -5, n_chars 99, negative n_chars, empty model -> clamped or None, no panic.
scalar_to_byte/byte_to_scalar round-trip at every boundary of "aè e\u{301}🌱b"; byte indices inside "è", U+0301, "🌱" and beyond end -> None.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `cargo +stable test --locked --no-default-features` passes in the spike directory

---

### TASK-06 — (b) PublishProbe Flatpak manifest, vendoring script and manifest contract test

**Wave**: 1
**Status**: [x]
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-16, FR-20, FR-22, NFR-02, NFR-03
**Files in scope**: `spikes/publish-offline/flatpak/io.github.paolo_santucci.Stesura.PublishProbe.json`, `spikes/publish-offline/flatpak/prepare.sh`, `spikes/publish-offline/tests/test_probe_manifest.py`
**Agent**: infra-ops
**Tech context**: flatpak-builder manifest, cargo vendor --locked, sha256-pinned archive sources, offline build

**Description**:
Experiment manifest per §5.2.4 and AD-02/AD-03: app id `...Stesura.PublishProbe`, runtime and SDK equal to the production manifest, `finish-args` equal as a set, Typst module as `archive` source with URL and sha256 copied from `container/Containerfile` (`only-arches: [x86_64]`, install to `/app/bin/typst`), module building `stesura-publish-probe` with `CARGO_NET_OFFLINE=true` and `cargo build --frozen --release`, installing fixtures under `/app/share/stesura-publish-probe/`. `prepare.sh` vendors the probe's locked crates with its own paths (production `flatpak/prepare.sh` untouched). Dictionary module (attempt 2) is NOT added unless TASK-21 documents attempt 1 failing. Production manifest, `flatpak.yml`, `container/` are read only.

**Test to write first** (TDD):
```
test_probe_manifest.py passes on the real files. Mutated copies each fail: extra or missing finish-arg, different runtime version, a source without sha256, Typst sha256 or URL differing from Containerfile, "--share=network" present, CARGO_NET_OFFLINE not "true", "--frozen" missing, a fixture containing "@preview".
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `python3 -I spikes/publish-offline/tests/test_probe_manifest.py` passes
- [x] `bash -n` and `shellcheck` clean on `prepare.sh`
- [x] Zero added finish-args relative to production

---

### TASK-07 — (b) Italian spell check module and fixtures

**Wave**: 2
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-04
**Spec refs**: FR-18, FR-19, FR-20, FR-21
**Files in scope**: `spikes/publish-offline/src/spelling.rs`, `spikes/publish-offline/fixtures/spell-mixed.txt`, `spikes/publish-offline/fixtures/spell-correct.txt`, `spikes/publish-offline/fixtures/personal-words.txt`, `spikes/publish-offline/fixtures/spell-expected.json`
**Agent**: nlp-engineer
**Tech context**: Hunspell affix/dictionary format, Italian elision and accents, spellbook crate (MPL-2.0), scalar offsets

**Description**:
Implement `spelling::{load_dictionary, check, PersonalWords, Misspelling, SpellError}` on `spellbook` (AD-04). Words are maximal alphabetic runs joined by internal ' or ’; ’ normalised to ' for lookup only; an elided token is accepted when the whole token is correct or when prefix-through-apostrophe and remainder are each correct. Fixtures: spell-mixed.txt has exactly one misspelled Italian word, spell-correct.txt has accents, elisions (’ and '), «»; spell-expected.json lists expected flagged words. Dictionary path is always an explicit stem. `zspell` is attempted only if `spellbook` cannot parse `it_IT.aff` (log in §6 when it happens). Test dictionaries are test-owned synthetic pairs; the runtime `it_IT` is exercised in TASK-16.

**Test to write first** (TDD):
```
Synthetic dictionary: text with one unknown word in text containing «», 🌱, accents -> exactly that word, scalar offsets slice back to the word, words_checked = word count.
"l’età", "l'età", "perché", "un’ora" -> 0 misspellings, offsets index original text. "l’etàx" -> one flagged word. Personal word flagged-not, also with ’; one-letter/case variant still flagged.
Empty, whitespace, digits only -> (empty, 0).
load_dictionary: .aff missing and .dic missing -> DictionaryMissing(path); garbage .aff and truncated .dic -> DictionaryInvalid{non-empty reason}, no panic.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `cargo +stable test --locked` passes; the checker crate and exact version are visible in `Cargo.lock` for the verdict

---

### TASK-08 — (b) net-check, CLI wiring and Typst fixtures

**Wave**: 2
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-04
**Spec refs**: FR-14, FR-15, FR-17, NFR-02, NFR-05
**Files in scope**: `spikes/publish-offline/src/net_check.rs`, `spikes/publish-offline/src/main.rs`, `spikes/publish-offline/fixtures/chapter.typ`, `spikes/publish-offline/fixtures/slow.typ`, `spikes/publish-offline/fixtures/font-request.typ`
**Agent**: rust-engineer
**Tech context**: Rust CLI, TCP connect with timeout, EvidenceRecord JSON lines, Typst fixtures (no @preview packages)

**Description**:
Implement `net-check` (connect to 1.1.1.1:443 with 2000 ms timeout; exit 0 only if the connect fails, record connected=false), the `export` and `spell` modes of §5.1.3 with exit codes 2 to 12, and EvidenceRecord output. Fixtures: chapter.typ (432x648 pt, three sections split by explicit page breaks, Italian sentence, only bundled fonts), slow.typ (long compile for the timeout case), font-request.typ (font present in the runtime but not bundled).

**Test to write first** (TDD):
```
net-check against a local listening port accepted by a test hook -> connected true -> exit 1; closed port -> connected false -> exit 0, record printed first.
export with fake typst: second export same destination -> exit 2; --typst missing -> exit 3; unknown flag -> exit 64; stdout lines each parse as EvidenceRecord.
spell on a synthetic dictionary pair: one flagged line + summary, exit 0; missing stem -> exit 10; invalid -> 11; non-UTF-8 text -> 12.
No fixture contains "@preview".
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `cargo +stable test --locked` passes; stdout holds only EvidenceRecord JSON lines

---

### TASK-09 — (a) ChapterSheetView, below-text sheet layer and title overlays

**Wave**: 2
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-03
**Spec refs**: FR-01, FR-02, FR-03, FR-04, FR-06, FR-08, FR-11
**Files in scope**: `spikes/chapter-sheets/src/view.rs`, `spikes/chapter-sheets/src/titles.rs`, `spikes/chapter-sheets/src/main.rs` (dispatcher: `--smoke`, `--check <scenario>`, `--latency`, `--check ime-dead-key`, `--a11y-probe`, `--manual`, unknown -> 64), stub check modules `spikes/chapter-sheets/src/checks/{scroll,boundary,latency,ime,a11y}.rs`
**Agent**: gnome-app-developer
**Tech context**: GTK4 TextView subclass, snapshot_layer BelowText, line_yrange, TextTag pixels-above-lines, add_overlay/move_overlay, accessible role Heading

**Description**:
Strategy S1 of §4.3.4: `ChapterSheetView` (gtk::TextView subclass) draws desk and one sheet per chapter in the BelowText layer from per-chapter left-gravity marks and `line_yrange`, recomputed every frame; chapter head space via buffer tag (titles never enter the buffer); layout-scale zoom 50/75/100/125/150/200 %; narrow-width rule; native undo disabled. `TitleOverlays`: one Heading level-1 label per chapter positioned in the head space. Check for the GNOME 50 floor (GTK >= 4.22, libadwaita >= 1.9) and exit 69 below it. Create the dispatcher and stub check modules so TASK-11, 12, 13 edit separate files. Record the three canon gaps (empty chapter, drop cap, pad-top versus head order) as `<!-- CANON GAP -->` comments for TASK-20. Only after S1 fails a Must criterion in TASK-12 may S2 (draw-only titles) be added, within the attempt budget.

**Test to write first** (TDD):
```
--smoke under xvfb on GTK >= 4.22: realises the view on the fixture, prints versions, exit 0; below the floor exit 69.
Buffer text equals Manuscript::project().text and title_chars_in_buffer = 0 after load.
Per-frame geometry: for a hand-built 3-chapter fixture the drawn sheet rectangle equals sheet_geometry::sheet_rect from the same extents; forced 3 px draw offset test hook produces a different rectangle (hook used by TASK-12).
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Builds with `cargo +stable build --locked --features gui` against GNOME 50 floor libraries or reports 69
- [x] No file outside `spikes/chapter-sheets/` touched
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (§6.4 Manuscript page; tokens page.desk, page.sheet, page.sheet-edge, page.ink, page.pad-top, type.chapter-head; Paper profile); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-10 — (c) ProbeTextWidget with injected IM context, inline preedit and surrounding text

**Wave**: 2
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-05
**Spec refs**: FR-23, FR-24
**Files in scope**: `spikes/text-input-a11y/src/widget.rs`, `spikes/text-input-a11y/src/main.rs` (wire `--manual` only)
**Agent**: gnome-app-developer
**Tech context**: gtk::Widget subclass, gtk::IMContext (preedit-start/changed/end, commit, retrieve-surrounding, delete-surrounding), pango::Layout with preedit spliced for display only, EventControllerKey::set_im_context

**Description**:
New `ProbeTextWidget` (AD-05) with the IMContext injected at construction. Preedit is drawn inline at the caret from the layout only (model never contains preedit); set_client_widget, focus_in/out, set_cursor_location; handle commit during preedit and preedit-end without commit; answer retrieve-surrounding from `TextModel::surrounding` (byte indices) and apply delete-surrounding via `TextModel::delete_surrounding` with scalar/byte conversion (ignore and log when byte_to_scalar is None). AccessibleText is TASK-15 and must not be started here. `--manual` opens the window for the owner's IBus session.

**Test to write first** (TDD):
```
With a recording fake IMContext driven from a unit-style GTK test: preedit-changed "à" then commit "è" -> model contains "è" once and preedit cleared; preedit-end without commit leaves the model unchanged; commit before preedit-end applied once.
retrieve-surrounding on "aè🌱b" caret after "è": set_surrounding called with text, byte caret 3, byte anchor 3.
delete-surrounding(-1,2) near text start clamped, nothing outside range changes; byte index inside "🌱" ignored without panic.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Compiles against gtk4 0.11 with `cargo +stable build --locked --features gui` or reports the missing binding for the TASK-22 stop rule
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (§8 accessibility; focus and caret rendering); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-11 — (a) BoundaryGuard and boundary-edits check

**Wave**: 3
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-09
**Spec refs**: FR-05, FR-06
**Files in scope**: `spikes/chapter-sheets/src/boundary_guard.rs`, `spikes/chapter-sheets/src/checks/boundary.rs`
**Agent**: gnome-app-developer
**Tech context**: GtkTextBuffer insert-text/delete-range interception, stesura_core Manuscript::replace on a clone, weak refs, RefCell borrow discipline

**Description**:
Implement `BoundaryGuard::attach` per §5.1.2: edits whose range contains a chapter separator are resolved through a clone of the mirrored `Manuscript`, the default emission is stopped and the result is applied as per-chapter deletions in the same user action; in-chapter edits pass through and update the mirror. Illegal or unexpressible edits are rejected and counted. Implement `--check boundary-edits` scenarios (typing at last char, Enter at chapter end, Backspace at first char, selection across two chapters then Delete, paste with newline across a boundary, IME commit during preedit at a boundary).

**Test to write first** (TDD):
```
After each scenario: buffer text == Manuscript::project().text, chapter count 100, separator intact.
Core replace error and an inexpressible edit: buffer unchanged, rejection counter +1, scenario fails only if a legal edit was rejected; end equality check always runs.
G_DEBUG=fatal-criticals run: no critical about invalidated iters, no RefCell double borrow.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Emits one A-BOUNDARY EvidenceRecord with buffer_equals_projection
- [x] Three consecutive runs give identical results

---

### TASK-12 — (a) alignment checks: scroll, resize, zoom, empty-trailing, large, titles

**Wave**: 3
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-09
**Spec refs**: FR-02, FR-03, FR-04, FR-06, FR-07, FR-08, NFR-01, NFR-05
**Files in scope**: `spikes/chapter-sheets/src/checks/scroll.rs` (and sibling `resize.rs`, `zoom.rs`, `empty_trailing.rs`, `large.rs`, `titles.rs` created here), `spikes/chapter-sheets/src/checks/mod.rs`
**Agent**: gnome-app-developer
**Tech context**: GTK4 widget-to-texture rendering with cairo renderer, frame clock after-paint, pixel_oracle, scripted scroll and resize

**Description**:
Implement the scenarios of §7.2: scroll (top, middle, bottom, top; scrollbar drag to end sampled every frame until idle validation; max_edge_jump_px), resize (1200, 800, 500 px), zoom (50, 75, 100, 125, 150, 200 with rewrap), empty-trailing (chapter 37 and trailing chapter, one letter typed), large (150,000-word fixture, release), titles (0 title chars in buffer, one Heading per chapter). The oracle is `pixel_oracle`, independent of the drawing code. Renderer forced to cairo and recorded. Misalignment above 1 px is exit 1.

**Test to write first** (TDD):
```
Each scenario prints an EvidenceRecord with max_misalignment_px <= 1.0 and exit 0 on the fixture.
Test hook with a 3 px forced draw offset -> exit 1, result fail.
Scrollbar drag before validation with an injected stale-geometry hook -> max_edge_jump_px > 1 reported and exit 1.
Width 500 px -> pad_x 24 and no sheet edge pixel inside an ink row.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] If S1 fails a Must criterion, the failing numbers are kept and S2 is attempted once per the budget; the outcome is not hidden
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (§4.4 page geometry, §6.4 Manuscript page; empty chapter has no canon state — CANON GAP already flagged); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-13 — (a) latency, dead-key IME and AT-SPI probe modes

**Wave**: 3
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-09, TASK-02
**Spec refs**: FR-07, FR-09, FR-10, NFR-01, NFR-04, NFR-05
**Files in scope**: `spikes/chapter-sheets/src/checks/latency.rs`, `spikes/chapter-sheets/src/checks/ime.rs`, `spikes/chapter-sheets/src/checks/a11y.rs`, `spikes/chapter-sheets/tools/latency_drive.sh`
**Agent**: gnome-app-developer
**Tech context**: GtkIMContextSimple dead keys under Xvfb, xdotool, EventControllerKey capture timing, AT-SPI via atspi_readback.py

**Description**:
`--latency` (release only; debug exits 64): key-press capture t0 to next after-paint t1, 500 chars into chapter 50, 3 runs, one right after a scrollbar jump, cpu and nproc recorded. `--check ime-dead-key` with `GTK_IM_MODULE=gtk-im-context-simple`: preedit_seen, committed_once, separator_kept at a chapter end; labelled automated, never IBus. `--a11y-probe`: stepwise caret placement for `atspi_readback.py`; checks title overlays report role heading and name; no bus -> exit 69.

**Test to write first** (TDD):
```
Debug build with --latency -> exit 64, nothing on stdout.
Release run on fixture: record with samples=500 per run, p95 field present; p95 >= 50 ms -> exit 1 (verified with an injected 60 ms delay hook).
dead-key: xdotool "dead_grave" then "e" -> text "è" present once, chapter count unchanged; at chapter end separator_kept true.
a11y-probe under dbus-run-session: readback of >=10 offsets matches; without bus exit 69.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] All three modes print schema-valid records and never turn 69 into pass

---

### TASK-14 — (c) ScriptedImContext and preedit, surrounding, dead-key checks

**Wave**: 3
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-10
**Spec refs**: FR-23, FR-24, FR-26, NFR-05, NFR-07
**Files in scope**: `spikes/text-input-a11y/src/scripted_im.rs`, `spikes/text-input-a11y/src/checks/preedit.rs`, `spikes/text-input-a11y/src/checks/surrounding.rs`, `spikes/text-input-a11y/src/checks/dead_key.rs`, `spikes/text-input-a11y/src/checks/mod.rs`, `spikes/text-input-a11y/src/main.rs`
**Agent**: gnome-app-developer
**Tech context**: GObject subclass of gtk::IMContext (test-only), scripted event sequences, GtkIMContextSimple dead keys

**Description**:
Test-only `ScriptedImContext` subclass that replays preedit-start/changed/end, commit, retrieve-surrounding and delete-surrounding sequences. Implement `--check preedit`, `--check surrounding` and `--check dead-key` (real IMMulticontext with gtk-im-context-simple under Xvfb). Records state which path was scripted; none counts as IBus evidence. If gtk4-rs 0.11 cannot subclass IMContext without unsafe FFI, stop per the (c) stop rule and report to TASK-22 instead of using unsafe.

**Test to write first** (TDD):
```
preedit: preedit_drawn_at_caret true, attributes_applied true, cancel_leaves_model true, committed_once true.
surrounding: surrounding_matches == samples over strings with accents, combining marks, 🌱; delete_clamped true; outside_text_unchanged true.
dead-key: dead_grave then e -> "è" once. Unknown flag -> exit 64.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Each mode prints schema-valid records; 3 consecutive runs identical

---

### TASK-15 — (c) AccessibleText implementation and AT-SPI probe

**Wave**: 3
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-10, TASK-02
**Spec refs**: FR-25, NFR-04, NFR-05
**Files in scope**: `spikes/text-input-a11y/src/accessible.rs`, `spikes/text-input-a11y/src/checks/a11y.rs`
**Agent**: gnome-app-developer
**Tech context**: gtk::AccessibleText interface (contents, caret position, selection, update_* notifications), role TextBox, AT-SPI readback

**Description**:
Implement `gtk::AccessibleText` for `ProbeTextWidget` (role TextBox) with character offsets: contents, contents_at, caret position, selection, plus `update_caret_position`, `update_contents`, `update_selection_bound` after every model change. Add `--a11y-probe` stepping through at least 10 offsets (accents, combining, astral emoji) for `atspi_readback.py`. If a needed binding is missing in gtk4-rs 0.11 and needs unsafe FFI, apply the (c) stop rule: stop, record, and flag ALTERNATIVE (hidden GtkTextView accessibility proxy) for TASK-22.

**Test to write first** (TDD):
```
Unit test of the interface methods on the widget: empty model -> "" and caret 0; "aè e\u{301}🌱b" -> contents slices by character offsets match the model at 12 offsets.
Under dbus-run-session: atspi_readback.py reports 0 mismatches over >= 10 offsets; after each edit the notification is emitted in the same main-loop iteration.
No bus -> exit 69, "not tested".
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Accessible contents never contain preedit text

---

### TASK-16 — (b) sandbox build and smoke script

**Wave**: 3
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-06, TASK-07, TASK-08
**Spec refs**: FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-22, NFR-02
**Files in scope**: `spikes/publish-offline/tools/sandbox_smoke.sh`, `spikes/publish-offline/tools/check_pdf.sh`, `spikes/publish-offline/tools/expected_spell.py`
**Agent**: infra-ops
**Tech context**: flatpak-builder offline build, flatpak run --unshare=network, poppler-utils (pdfinfo, pdffonts, pdftotext), sha256 mutation check

**Description**:
Script the sandbox proof of §4.3.2: build the PublishProbe Flatpak offline, run net-check, export `chapter.typ` to the app data dir, host-side checks (Pages: 3, size 432 x 648, every pdffonts row emb=yes and within the Typst-embedded set, pdftotext contains the Italian sentence), font-request check, failure paths (second export exit 2 with unchanged sha256, missing typst exit 3, slow.typ with 500 ms exit 4, no .partial), spell attempt 1 against `/usr/share/hunspell/it_IT` inside the sandbox (words_checked > 0, flagged list equals spell-expected.json, spell-correct yields none, personal word not flagged). Mutated-sha256 manifest copy must fail `flatpak-builder --download-only`. If attempt 1 finds no dictionary, record it and add the checksummed dictionary module as the single permitted next step in TASK-06 files via a §6 Plan Changes entry. Run once locally when flatpak-builder is available and keep the raw output; if unavailable, record the limitation instead of claiming a pass.

**Test to write first** (TDD):
```
Script exits non-zero when: pdffonts shows emb=no, Pages != 3, flagged list differs, words_checked == 0, net-check connects, any finish-arg added. Dry run against fixtures with a broken fake PDF -> check_pdf.sh exits 1.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] `bash -n` and `shellcheck` clean
- [x] Output is raw evidence for TASK-21; no permission widening used

---

### TASK-17 — (a) chapter-sheets workflow

**Wave**: 4
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-11, TASK-12, TASK-13
**Spec refs**: FR-01, FR-07, NFR-02, NFR-07
**Files in scope**: `.github/workflows/chapter-sheets-spike.yml`
**Agent**: infra-ops
**Tech context**: GitHub Actions on ubuntu-26.04, Xvfb, dbus-run-session, at-spi-bus-launcher, pkg-config floor gate

**Description**:
New workflow, path-filtered on `spikes/chapter-sheets/**`, `spikes/m3-common/**` and itself; `permissions: contents: read`; own concurrency group with cancel-in-progress; floor gate (`pkg-config --atleast-version=4.22 gtk4`, `1.9 libadwaita-1`); `--locked` everywhere; no `curl`; every automated check 3 times with the same seed; release latency step; `verdict_lint.py --experiment a --final` step. Existing workflows are not touched.

**Test to write first** (TDD):
```
YAML parses (python3 -I yaml.safe_load); a grep over the file finds no "curl", no "sudo install", every cargo call has --locked; the floor gate step precedes all checks; concurrency group unique to this file.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Workflow lint passes locally (yamllint or yaml parse)

---

### TASK-18 — (b) publish-offline workflow

**Wave**: 4
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-16
**Spec refs**: FR-14, FR-16, FR-22, NFR-02, NFR-03
**Files in scope**: `.github/workflows/publish-offline-spike.yml`
**Agent**: infra-ops
**Tech context**: GitHub Actions on ubuntu-24.04, flatpak-builder, poppler-utils, offline build

**Description**:
New workflow path-filtered on `spikes/publish-offline/**`, `spikes/m3-common/**`, `flatpak/io.github.paolo_santucci.Stesura.json`, `container/Containerfile` and itself; runs `test_probe_manifest.py`, `tests/test_flatpak.py`, calls `tools/sandbox_smoke.sh`, uploads the evidence JSONL, runs verdict_lint --final for (b); only fetched artefact is the Typst archive through flatpak-builder with sha256.

**Test to write first** (TDD):
```
YAML parses; no unchecksummed download step; poppler-utils installed before the smoke; concurrency group unique; permissions contents: read.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Workflow lint passes locally

---

### TASK-19 — (c) text-input-a11y workflow

**Wave**: 4
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-14, TASK-15
**Spec refs**: FR-23, FR-24, FR-25, NFR-02, NFR-07
**Files in scope**: `.github/workflows/text-input-a11y-spike.yml`
**Agent**: infra-ops
**Tech context**: GitHub Actions on ubuntu-26.04, Xvfb, dbus-run-session, at-spi-bus-launcher

**Description**:
New workflow, path-filtered, floor gate, `--locked`, 3 repeats of preedit, surrounding, dead-key and a11y-probe checks with `atspi_readback.py`, `verdict_lint --experiment c --final`. Steps label results "automated, Xvfb, scripted IM" and never as IBus or Orca.

**Test to write first** (TDD):
```
YAML parses; floor gate first; no curl; concurrency group unique; a11y step runs under dbus-run-session.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Workflow lint passes locally

---

### TASK-20 — (a) run the suite, write VERDICT.md, canon gaps and conditional ADR

**Wave**: 5
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-17, TASK-01
**Spec refs**: FR-11, FR-12, FR-13, FR-27, FR-29, NFR-01, NFR-05
**Files in scope**: `spikes/chapter-sheets/VERDICT.md`, `spikes/chapter-sheets/README.md`, `docs/decisions/ADR-15-*.md` (only on FAIL; create `docs/decisions/` if absent)
**Agent**: gnome-app-developer
**Tech context**: Experiment verdict writing, GTK evidence, ADR authoring

**Description**:
Fill the verdict from TASK-01's template with header (time box, stop rule, hit or not), versions, backend, build profile, hardware, and one row per criterion A-BUILD to A-CANON with Kind, Result, Evidence (local run output now; CI run links added by TASK-23). A-ORCA-MANUAL and A-IME-MANUAL stay "not tested" with path and reason unless a real session was performed. A-CANON records the three canon gaps with a decision each. On any failed Must criterion after S1 and S2 (or a stop-rule hit): write ADR "custom-widget fallback" (Status Proposed, linking the verdict and run) and prepare the plan §8 line text in the verdict Consequences for TASK-23. Do not edit the LP plan or DEVELOPMENT.md here. The 2026-12-07 results appear only under History.

**Test to write first** (TDD):
```
verdict_lint.py --experiment a --final passes (exit 0). A deliberately broken copy (missing A-CANON) fails. On FAIL outcome the ADR file exists with Context, Decision, Alternatives, Consequences, Status.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Every criterion carries exactly one of automated, manual, not tested
- [x] Outcome PASS or FAIL stated in one sentence "MC-01: ..."

---

### TASK-21 — (b) write VERDICT.md with Typst mode and spell checker record

**Wave**: 5
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-18, TASK-01
**Spec refs**: FR-20, FR-21, FR-22, FR-27, FR-29
**Files in scope**: `spikes/publish-offline/VERDICT.md`, `spikes/publish-offline/README.md`
**Agent**: infra-ops
**Tech context**: Flatpak sandbox evidence, Typst process mode, spellbook, dictionary licence recording

**Description**:
Run `tools/sandbox_smoke.sh` (locally if tools exist, otherwise state it), then write the verdict: Typst version from inside the sandbox, mode "process", spellbook version from `Cargo.lock`, dictionary path and licence as read from the runtime or module metadata, aarch64 untested (OQ-10), production-manifest integration risk for phase 11, and one sentence "MC-02: pass|fail because ..." answering OQ-14. B-PERMISSIONS compares finish-args with production. A pass that needs a new permission is recorded as fail.

**Test to write first** (TDD):
```
verdict_lint.py --experiment b --final exits 0; a copy with B-RECORD missing the checker version fails; B-OFFLINE "pass" without a net-check record in the evidence file fails the lint.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] MC-02 sentence present
- [x] Experiment evidence never cites completed-run links that do not exist; pending runs are marked pending

---

### TASK-22 — (c) run the suite, write VERDICT.md, conditional alternative ADR

**Wave**: 5
**Status**: [x]
**Parallel**: yes
**Depends on**: TASK-19, TASK-01
**Spec refs**: FR-23, FR-24, FR-25, FR-26, FR-27, NFR-04, NFR-05
**Files in scope**: `spikes/text-input-a11y/VERDICT.md`, `spikes/text-input-a11y/README.md`, `docs/decisions/ADR-*.md` (next free number after any ADR-15 written by TASK-20; only on ALTERNATIVE or FAIL)
**Agent**: gnome-app-developer
**Tech context**: GTK input methods, AT-SPI, ADR authoring

**Description**:
Fill the (c) verdict: C-PREEDIT, C-SURROUNDING, C-ATEXT automated parts, C-MANUAL (IBus composing engine plus ibus-typing-booster, Orca on GNOME 50 Wayland) "not tested" with path and reason unless performed by a named person, with session details. One sentence "MC-03: pass|fail|alternative because ...". If a stop rule hit (missing gtk4-rs binding needing unsafe, or a part not shown on 4.22): outcome ALTERNATIVE with an ADR proposing the hidden GtkTextView accessibility proxy, Status Proposed; the verdict cannot be final-PASS until the owner approves it (lint enforces).

**Test to write first** (TDD):
```
verdict_lint.py --experiment c --final exits 0 on PASS; on ALTERNATIVE with ADR Status Proposed it exits 1 (recorded as outstanding owner approval).
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] States which of preedit, surrounding text and accessible text were automated and which manual

---

### TASK-23 — Integration of shared files: root exclude list, DEVELOPMENT.md checkpoint, plan section 8

**Wave**: 6
**Status**: [x]
**Parallel**: no
**Depends on**: TASK-20, TASK-21, TASK-22
**Spec refs**: FR-13, FR-26, FR-27, FR-28, NFR-06
**Files in scope**: `Cargo.toml` (root, `[workspace].exclude` only), `DEVELOPMENT.md` (append one M3 checkpoint), `docs/plans/lp-20261217-stesura-1-0-plan.md` (section 8, append, only if a fallback or alternative exists)
**Agent**: rust-engineer
**Tech context**: Cargo workspace exclude, documentation checkpoint; minimal rebase-friendly edits (M2 runs concurrently on shared files)

**Description**:
The only task that touches shared files, done last so that conflicts with the concurrent M2 run are limited to three small hunks. Fetch and rebase on current main first, then append the three paths to `exclude` (no member, dependency or lockfile change), append the M3 checkpoint to `DEVELOPMENT.md` (three outcomes, local evidence, exact-SHA completed run links only, 2026-12-07 as history, ADR links, remaining gaps, next step), and add the LP plan section 8 line in the file's own format for each failed/alternative outcome. Filling CI run links requires the owner's approval to push the draft PR; without it keep "pending" and say so.

**Test to write first** (TDD):
```
git diff --exit-code Cargo.lock; cargo test --locked --no-default-features still reports >= 67 passed and 0 ignored; each spike still builds with `cargo +stable build --locked` from its directory; with exclude removed in a scratch copy cargo reports the nested-workspace error (proves the edit is meaningful, or is noted as not needed because of the own [workspace] tables).
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Root diff is the exclude list only
- [x] DEVELOPMENT.md hunk is append-only

---

### TASK-24 — Final guards: diff guard, evidence lint, core gates

**Wave**: 7
**Status**: [x]
**Parallel**: no
**Depends on**: TASK-23
**Spec refs**: FR-28, FR-29, NFR-02, NFR-03, NFR-05, NFR-06
**Files in scope**: `spikes/m3-common/diff_guard.sh`, `spikes/m3-common/test_diff_guard.sh`
**Agent**: test-writer-fixer
**Tech context**: git diff path guards, verdict lint, gate re-run

**Description**:
Add and run the guards of §7.3: `git diff main...HEAD --name-only` has 0 paths under `src/` or `crates/stesura-core/`; root change is the exclude list only; no spike appears as a dependency of the app or core; `Cargo.lock` of the root unchanged; `test_flatpak.py` untouched and passing; no `#[ignore]` or unchecksummed download in new files; all three `verdict_lint --final` results and all EvidenceRecord files validate against the schema (incl. TASK-02 output).

**Test to write first** (TDD):
```
Guard run on a scratch branch with a one-line change under src/ -> exit 1; on the real M3 branch -> exit 0.
```

**Acceptance criteria**:
- [ ] Test written and failing before implementation starts
- [x] Implementation makes the test pass
- [x] No regressions in existing tests (no `#[ignore]`; root workspace and `stesura-core` untouched)
- [x] Results reported with exact outcomes; unavailable gates stated, not claimed

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list.
7. Spike rule: no file under `src/`, `crates/`, `container/`, existing workflows, `STATUS.yaml` or the production Flatpak manifest may be changed outside TASK-23; TASK-23 limits itself to the three listed shared files.
8. Evidence rule: no verdict row may cite Xvfb, a scripted IM context or a synthetic `commit` as IBus, Orca or Wayland evidence; exit 69 is "not tested"; 2026-12-07 results are history only; cancelled or pending runs are not evidence.
9. No `#[ignore]`, no unchecksummed download, no `--share=network`, no added Flatpak `finish-args`.
10. Time boxes are attempt budgets (spec §4.3.4); when a stop rule hits, stop, keep results, record the reason in the verdict.

---

## 6. Plan Changes

<!-- Append-only log. -->

- 2026-12-20 | TASK-03, TASK-04, TASK-05 | changed | Each spike Cargo.toml declares its own empty `[workspace]` table so it builds before the root `exclude` edit (TASK-23) and wave 1 needs no shared file; `exclude` is still added late as the spec requires | —
- 2026-12-20 | TASK-04, TASK-05, TASK-09 | added | Skeleton tasks create dispatcher and stub modules so later same-spike tasks edit disjoint files and can run in parallel | —
- 2026-12-20 | TASK-20, TASK-22 | added | ADR numbering: TASK-20 uses ADR-15 if needed, TASK-22 uses the next free number; M2 may add ADRs concurrently, so take the next free number at write time | —
- 2026-12-20 | all | changed | Agent assignment uses only deployed agents (rust-engineer, gnome-app-developer, infra-ops, test-writer-fixer, nlp-engineer); no general-purpose task | —
- 2026-12-21 | TASK-24 | verified at close | diff_guard.sh exits 0 on the merged M3 changes (e125c63, 7866a5d against e2bf375); its tests pass 17/17. The "failing before implementation" step is not evidenced and stays unchecked | —
