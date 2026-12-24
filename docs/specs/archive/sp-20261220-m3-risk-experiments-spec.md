> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] M3 Risk experiments decided (sheets, Typst and spelling, IME and accessible text)

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 3
```

**Date**: 2026-12-20
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: pending
**Status**: archived
**Archived-date**: 2026-12-21
**Plan ref**: `docs/plans/sp-20261220-m3-risk-experiments-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section. -->

### 1.1 Why this work exists

Parent: LP-spec `docs/specs/lp-20261217-stesura-1-0-spec.md` (phase 3, milestone M3 of `docs/plans/lp-20261217-stesura-1-0-plan.md`). The parent's §1.2 says the decisive risks of the first user test are unproven and would cause large rework if found late. Three of them are the subject of M3: R-05 and R-16 (chapter sheets on `GtkTextView`, D-04 and D-05), R-06 (IME and accessible text in a custom widget) and R-09 and R-10 (Typst and Italian spell check inside the offline Flatpak). Milestone M6 (continuous editor), phase 9 (spelling), phase 10 (page views) and phase 11 (PDF) all depend on the answers. Parent FRs in scope: FR-15, FR-26, FR-28, FR-29, **feasibility only**.

In this spec the FR and NFR IDs are local to M3; each FR names its parent FR. The deliverable is a set of written pass/fail verdicts plus sandbox smokes. It is not production code (parent §9 "Spike").

### 1.2 Current state (from the M3 assessment, `docs/specs/sp-20261220-m3-risk-experiments-assessment/consolidated-inputs.md`)

- M1 is merged: `stesura-core` is a GTK-free crate and the GTK floor is the GNOME 50 runtime (gtk4 0.11 with `v4_22`, libadwaita 0.9 with `v1_9`).
- The pagination spike (`spikes/native-pagination/`) pins gtk4 0.9 and libadwaita 0.7, has no `Cargo.lock`, no `--locked`, a commit-only IME path and no accessible text. Its 2026-12-07 results do not carry over to the GNOME 50 floor and must not be reused as an M3 verdict.
- Its CI downloads Typst with `curl` and no checksum. The container pins Typst by URL and sha256, x86_64 only. No Typst, PDF, dictionary or spell-check evidence exists inside the Flatpak; `spikes/` is excluded from the Flatpak build.
- The live editor is a single-chapter `GtkTextView`; there is no multi-chapter sheet drawing, no chapter fixture and no accessibility-bus test in CI. Application CI requires `ignored == 0` and at least 67 core tests.
- UAT gates passed: 0 of 6.

### 1.3 Who is affected

The owner and later milestone authors: a wrong or missing verdict means rework in M6, phase 9, 10 or 11, or a first user test without PDF, spelling or screen-reader support. End authors are affected only indirectly, through the decisions these experiments feed.

### 1.4 Scope boundary

**In scope:** (a) a throwaway chapter-sheet experiment on `GtkTextView` with a verdict against every parent §6.1 phase-3(a) criterion; (b) a sandbox smoke that exports a PDF with embedded fonts and flags a misspelled Italian word offline, with Typst mode and spell checker recorded (OQ-14); (c) a custom-widget experiment showing preedit, surrounding text and accessible text on the GNOME 50 floor; written, dated verdicts, an ADR and a plan §8 entry where a fallback or alternative is needed.

**Out of scope:** any change to `src/ui.rs`, `Workspace`, the app `--smoke` run or `stesura-core`; production sheet drawing, editor, export, preview, spelling UI or page widget (M6, phases 9 to 11); promoting spike code into `src/`; dictionary licence audit beyond recording what the experiment uses (R-10, separate review); aarch64 Typst; Orca or Wayland readiness claims beyond what is actually performed; widening Flatpak permissions; dates or estimates (D-10).

### 1.5 Vision alignment

Checked against `docs/canon/product-vision.md`: the work serves B1 (native GNOME, GTK-free core, Flatpak) and P3 (offline, no network for ordinary work), and keeps P5 (spelling on demand, no unrequested underlines). It touches none of NG1 to NG7. No conflict.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section. -->

| ID | Requirement | Priority |
|----|-------------|----------|
| **Experiment (a): chapter sheets on GtkTextView (parent FR-15, R-05, R-16)** | | |
| FR-01 | The spike for experiment (a) builds locked, outside the main workspace, against the GNOME 50 floor crate versions (gtk4 0.11, libadwaita 0.9). | Must |
| FR-02 | Sheet edges stay aligned with the first and last line of each chapter while the view scrolls. | Must |
| FR-03 | Sheet edges stay aligned with the text when the window is resized. | Must |
| FR-04 | Sheet edges stay aligned with the text at every zoom step offered by the experiment. | Must |
| FR-05 | Sheet edges stay aligned after insertion and deletion at, and across, chapter boundaries. | Must |
| FR-06 | An empty chapter and a trailing chapter each get a correctly drawn sheet. | Must |
| FR-07 | On the 150,000-word, 100-chapter synthetic fixture the sheets stay aligned and typing stays within NFR-01. | Must |
| FR-08 | Chapter titles are drawn in the space before each chapter and never exist in the text buffer. | Must |
| FR-09 | IME preedit works inside the sheet editor. | Must |
| FR-10 | The sheet editor exposes its chapter text and caret to the accessibility bus, and the Orca path is stated. | Must |
| FR-11 | Each canon shortfall found (drop cap, sheet geometry inside the scroller, hyphenation) is recorded as a canon gap with a decision. | Should |
| FR-12 | A written verdict covers every parent §6.1 phase-3(a) criterion, each marked pass, fail or not tested. | Must |
| FR-13 | If any criterion fails, an ADR records the custom-widget fallback and plan §8 gets an entry. | Must |
| **Experiment (b): Typst PDF and Italian spelling in the offline Flatpak (parent FR-29, FR-26, R-09, R-10)** | | |
| FR-14 | Inside the Flatpak sandbox with no network, the experiment exports a PDF from a synthetic chapter fixture. | Must |
| FR-15 | Every font used by the exported PDF is embedded. | Must |
| FR-16 | Typst is a pinned, checksummed binary and the export uses only bundled fonts. | Must |
| FR-17 | A failed or cancelled export returns a typed error, leaves no partial file and refuses to overwrite an existing file. | Should |
| FR-18 | Inside the sandbox with no network, the spell check flags a misspelled Italian word. | Must |
| FR-19 | The spell check does not flag correct Italian words with accents and elisions, or a personal word added by the author. | Must |
| FR-20 | The Italian dictionary is read from the runtime or the bundle, and its licence and the checker licence are recorded. | Should |
| FR-21 | The verdict records the Typst mode (process or library), the spell checker crate and version, and a pass or fail for MC-02 (OQ-14). | Must |
| FR-22 | Flatpak permissions after the experiment are identical to those before it. | Must |
| **Experiment (c): IME and accessible text for a custom widget (parent FR-28, R-06)** | | |
| FR-23 | A new custom-widget experiment shows IME preedit inline at the caret on the GNOME 50 floor. | Must |
| FR-24 | The widget supplies surrounding text to the input method and applies a delete-surrounding request. | Must |
| FR-25 | The widget implements accessible text so that text, caret and selection can be read back over AT-SPI. | Must |
| FR-26 | The verdict states which parts were automated and which manual, or an alternative is approved by ADR if preedit, surrounding text or accessible text cannot be demonstrated. | Must |
| **Cross-cutting** | | |
| FR-27 | Every verdict is a dated section with exact versions, backend, build profile and the declared time box and stop rule of its experiment. | Must |
| FR-28 | No experiment code is added to `src/`, `stesura-core`, `Workspace`, `build_window` or the app `--smoke` run. | Must |
| FR-29 | Existing 2026-12-07 spike evidence is cited as history only and is not counted as a verdict. | Should |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Performance | Typing stays responsive in experiment (a) (parent NFR-01). | [ASSUMED] p95 input-to-render below 50 ms on the 150,000-word, 100-chapter fixture, release profile, hardware and results recorded; sheet misalignment at most 1 logical pixel in every automated check. |
| NFR-02 | Reproducibility | Experiments build and run from pinned inputs (parent NFR-09, R-09). | 0 unchecksummed downloads in any new or changed workflow or manifest; `Cargo.lock` committed and `--locked` used in 100 % of spike builds; the sandbox smoke runs with 0 network access. |
| NFR-03 | Security | Sandbox surface does not grow (parent NFR-08). | 0 added `finish-args` entries; `tests/test_flatpak.py` permission assertions unchanged and passing. |
| NFR-04 | Accessibility | Accessible text is verifiable (parent NFR-04). | Text and caret offset read back over AT-SPI equal the model at 10 or more sampled offsets that include accented letters, grapheme clusters and an astral emoji; 0 mismatches. |
| NFR-05 | Evidence integrity | Verdicts do not overclaim. | 100 % of verdict criteria carry one label (automated, manual or not tested); 0 claims of IME, Orca or Wayland evidence from a synthetic `commit` signal or Xvfb alone; a manual result appears only if it was performed. |
| NFR-06 | Maintainability | Gates stay intact (parent NFR-07). | Core tests at least 67 passed and 0 ignored; `stesura-core` has 0 new dependencies and still builds with `--no-default-features` and for `aarch64-linux-android`; no `#[ignore]` in new tests. |
| NFR-07 | Determinism | Fixtures and checks repeat. | Fixtures are synthetic and seeded; 3 consecutive runs of each automated check give identical results. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

Canon read: `docs/canon/ui-design-bible.md` (§4.1 page profiles, §4.3 typography, §4.4 page geometry, §6.4 Manuscript page, §8 accessibility). Spec canon `docs/canon/spec/` is absent (see the note at the end of §6.1).

### 4.0 Architecture decisions for M3

These settle OQ-04 to OQ-08 and assessment blockers C1 to C3 for this milestone only. None of them changes production code or an approved ADR; an ADR is written only on a failed criterion (FR-13) or an alternative for (c) (FR-26).

| ID | Decision | Alternatives rejected and why |
|----|----------|-------------------------------|
| AD-01 (OQ-05) | Each experiment is its **own Cargo project under `spikes/`**, outside the workspace, with a committed `Cargo.lock`, built with `cargo +stable … --locked` and gated by its own path-filtered workflow: `spikes/chapter-sheets/` (a), `spikes/publish-offline/` (b), `spikes/text-input-a11y/` (c). The root `Cargo.toml` `exclude` list gains the three paths; nothing else at the root changes. | A workspace member under `crates/`: puts experiment dependencies (spell checker, GTK subclasses) into the root `Cargo.lock`, the vendored app Flatpak sources and application CI, and parent §5.3 would then require container seed, bootstrap and contract-test changes for throwaway code. Extending `spikes/native-pagination/`: it pins gtk4 0.9, has no lockfile, and the assessment forbids growing `surface.rs`; its 2026-12-07 results stay history (FR-29). |
| AD-02 (OQ-06, C1) | Experiment (b) runs in a **separate experiment Flatpak** `io.github.paolo_santucci.Stesura.PublishProbe` built from `spikes/publish-offline/flatpak/`: same runtime (`org.gnome.Platform//50`), same SDK and rust-stable extension, same offline vendoring mechanism (`cargo vendor --locked`, `CARGO_NET_OFFLINE=true`, `--frozen`), and `finish-args` **identical** to the production manifest (asserted by a contract test that reads both files). It is run with `--unshare=network`. The production manifest, `flatpak/prepare.sh` and `flatpak.yml` are not changed. | Adding a Typst module to the production manifest: ships an experiment binary in the development bundle before phase 11 and makes `flatpak.yml` a gate for throwaway code. A distinct app ID also guarantees the probe is never installed over the development app. The residual risk (the production manifest integration itself) is recorded in the verdict for phase 11. |
| AD-03 (C2, OQ-07) | Typst runs as a **controlled process**: the pinned release binary Typst 0.13.1 x86_64-musl, fetched as a Flatpak `archive` source with the same URL and sha256 as `container/Containerfile` (`TYPST_SHA256`), `only-arches: [x86_64]`, installed to `/app/bin/typst` and invoked by absolute path, with `--ignore-system-fonts`, `--root` set to the fixture directory, a cleared environment, a timeout and a cancel flag. Fonts are the ones embedded in the pinned binary (Libertinus Serif, New Computer Modern, DejaVu Sans Mono); no font download. Library mode is **not tested** unless process mode fails a Must criterion (then one attempt, stop rule below). | Library mode first: pulls the whole Typst crate graph into vendoring for a question the process mode can answer; the parent OQ-14 assumption is process mode. Bundling Gelasio now: font choice is Q-11, phase 6. |
| AD-04 (C3, OQ-07) | The spell checker is the pure-Rust, Hunspell-compatible crate **`spellbook`** (MPL-2.0), exact version taken from the spike `Cargo.lock` into the verdict. Dictionary attempt 1: the runtime's `/usr/share/hunspell/it_IT.{aff,dic}`; attempt 2 (only if attempt 1 finds no file): an `archive`/`file` module with sha256, installed to `/app/share/hunspell/`. The dictionary path is an explicit CLI argument, never a silent search. | `hunspell-rs` (C FFI): complicates the GTK-free, Android-buildable core that OQ-14 targets. Enchant or libspelling: GTK-side, not core. `zspell`: second choice, tried only if `spellbook` cannot parse `it_IT.aff`. |
| AD-05 (OQ-08) | Experiment (c) is a **new `gtk::Widget` subclass** `ProbeTextWidget` implementing `gtk::AccessibleText` (role `TextBox`), with its `gtk::IMContext` **injected at construction**: `gtk::IMMulticontext` in real runs, a test-only `ScriptedImContext` subclass in automated runs. | Extending `surface.rs` (forbidden by the assessment); a hidden `GtkTextView` for accessibility (kept as the named alternative if `AccessibleText` cannot be demonstrated; then ADR per FR-26). |
| AD-06 (OQ-04) | Time boxes are **attempt budgets, not durations** (D-10 forbids dates and estimates). Each experiment declares its budget and stop rule in its verdict header before the first check runs (table in §4.3.4). | Calendar time boxes: excluded by D-10. |
| AD-07 | Experiment (a) depends **read-only** on `stesura-core` (path dependency) to validate boundary edits with `Manuscript::replace` and `Manuscript::project`, instead of copying offset logic (assessment anti-pattern). No file under `crates/` or `src/` changes, and nothing in production depends on a spike. FR-28's "spike code that imports a production module is rejected" is read as *production code importing spike code, or spike code copied into production*; this reading needs confirmation (reported to the orchestrator). | Copying the separator and offset rules into the spike: duplicates a core business rule and would let the spike pass against a divergent rule. |

### 4.1 Components involved

Canon vocabulary for experiment (a) is the §6.4 **Manuscript page** anatomy: *desk → sheet → chapter head → paragraphs (drop cap on the first) → scene breaks → marks*, with tokens `page.desk`, `page.sheet`, `page.sheet-edge`, `page.ink`, `page.ink-muted`, `page.width`, `page.pad-x`, `page.pad-top`, `page.pad-bottom`, `type.body.size`, `type.body.line-height`, `type.chapter-head`, `type.dropcap.lines`. Profile used: Paper.

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `spikes/chapter-sheets/` | New | Experiment (a). Library (GTK-free, `--no-default-features`): `fixture` (seeded 100-chapter, 150,000-word synthetic book with Italian accents, elisions, «», 🌱, one empty and one empty trailing chapter), `sheet_geometry` (pure sheet rectangle maths from line extents and tokens), `pixel_oracle` (edge and ink-row detection on an RGBA buffer), `latency_stats` (p50/p95/max). GUI (`gui` feature): `ChapterSheetView`, `TitleOverlays`, `BoundaryGuard`, CLI checks in `main.rs`. |
| `ChapterSheetView` (in (a)) | New | `gtk::TextView` subclass. Draws the **desk** and one **sheet** per chapter in `snapshot_layer(TextViewLayer::BelowText)` from chapter-start `GtkTextMark`s and `line_yrange`, recomputed every frame (no cached geometry). Reserves the **chapter head** space with a buffer tag (`pixels-above-lines` on each chapter's first line, `type.chapter-head` 4 em above, 2 em below); tags are not characters, so titles never enter the buffer. Native undo disabled (parent §5.1). |
| `TitleOverlays` (in (a)) | New | One `gtk::Label` per chapter, accessible role `Heading` with level 1, placed with `TextView::add_overlay` in the chapter-head space and moved with `move_overlay` when extents change. This is the declared **Orca path** for titles (FR-10): visible to AT-SPI, absent from the buffer. Fallback T2 (draw-only Pango title in the layer) is tried only if overlays fail alignment or NFR-01; T2 has no screen-reader path and is recorded as such. |
| `BoundaryGuard` (in (a)) | New | Connects to the buffer's `insert-text` and `delete-range` before the default handler. For edits whose range contains a chapter separator it asks a mirrored `stesura_core::manuscript::Manuscript` (`replace` on a clone) for the result, stops the default emission and applies the core result as per-chapter deletions inside the same user action, so the virtual separator survives (FR-05). In-chapter edits pass through and only update the mirror. |
| `spikes/publish-offline/` | New | Experiment (b). GTK-free binary `stesura-publish-probe` with modules `typst_process` (`export_pdf`), `spelling` (`check`), `net_check`; fixtures (`chapter.typ`, `slow.typ`, `font-request.typ`, `spell-*.txt`, `personal-words.txt`); experiment manifest and `prepare.sh` under `flatpak/`; contract test `tests/test_probe_manifest.py`. |
| `spikes/text-input-a11y/` | New | Experiment (c). Library (GTK-free): `text_model` (text, caret, selection in Unicode scalar offsets; conversions scalar ↔ UTF-8 byte; clamped delete-surrounding). GUI: `ProbeTextWidget`, `ScriptedImContext`, CLI checks. |
| `spikes/m3-common/` | New | Shared, Python only: `verdict_lint.py` (+ `test_verdict_lint.py`), `atspi_readback.py` (AT-SPI readback driver used by (a) and (c)), `evidence_schema.json`. No Rust shared between spikes. |
| `.github/workflows/chapter-sheets-spike.yml`, `publish-offline-spike.yml`, `text-input-a11y-spike.yml` | New | One workflow per experiment, path-filtered on its spike, `spikes/m3-common/**` and itself (plus, for (b), `flatpak/io.github.paolo_santucci.Stesura.json` and `container/Containerfile` because its contract test reads them). `permissions: contents: read`, own concurrency group. (a) and (c) run on `ubuntu-26.04` with a floor gate `pkg-config --atleast-version=4.22 gtk4` and `--atleast-version=1.9 libadwaita-1`; (b) runs on `ubuntu-24.04` like `flatpak.yml` (host libraries are irrelevant inside the runtime). No `curl` download: the only fetched artefact is the Typst archive, through flatpak-builder with sha256. |
| Root `Cargo.toml` | Existing (edit) | `exclude` gains three paths. Touching it triggers `application.yml`, which re-proves the core and app gates (NFR-06). |
| `crates/stesura-core` | Existing (read-only) | Path dependency of (a) only. Unchanged; still GTK-free, Android-buildable, ≥ 67 tests, 0 ignored. |
| `flatpak/io.github.paolo_santucci.Stesura.json`, `tests/test_flatpak.py` | Existing (read-only) | Source of truth for the permission set the probe manifest must equal (FR-22); `test_flatpak.py` unchanged and run in the (b) workflow. |
| `container/Containerfile` | Existing (read-only) | Single source of the Typst version and sha256; the probe manifest test asserts equality. |
| `spikes/native-pagination/` | Existing (read-only) | History only (FR-29); its unchecksummed `curl` step is not copied and not changed. |
| Each spike's `VERDICT.md` | New | The written verdict (format §5.2.2), created at the start with every criterion `not tested` and outcome `PENDING`. |
| `docs/decisions/ADR-15-…md` | New, conditional | Only on an (a) fail (custom-widget fallback) or a (c) alternative; next free number after ADR-14. Linked from `DEVELOPMENT.md` (parent OQ-18). |
| `docs/plans/lp-20261217-stesura-1-0-plan.md` §8 | Existing (append, conditional) | One line per fallback or alternative, in the file's own format. |
| `DEVELOPMENT.md` | Existing (append) | M3 checkpoint per AGENTS.md §4 with the three outcomes and run links. |
| `src/`, `Workspace`, `build_window`, `ui::smoke`, app `--smoke` | Existing | **Not touched** (FR-28). |

### 4.2 Component interactions

Component layout and dependency direction (arrows point at what is used; nothing points into a spike from production):

```mermaid
flowchart LR
    subgraph prod["Production, unchanged"]
        core["crates/stesura-core"]
        app["stesura app, src/"]
        pman["flatpak/...Stesura.json"]
        cfile["container/Containerfile"]
    end
    subgraph spikes["spikes/, outside the workspace"]
        a["chapter-sheets (a)"]
        b["publish-offline (b)"]
        c["text-input-a11y (c)"]
        common["m3-common (Python)"]
    end
    app --> core
    a -->|"read-only path dependency"| core
    b -->|"contract test reads finish-args"| pman
    b -->|"contract test reads Typst pin"| cfile
    a --> common
    b --> common
    c --> common
```

Experiment (a), one alignment check and one boundary edit:

```mermaid
sequenceDiagram
    participant CI as chapter-sheets-spike.yml
    participant Main as main.rs check runner
    participant View as ChapterSheetView
    participant Guard as BoundaryGuard
    participant Core as stesura_core Manuscript
    participant Oracle as pixel_oracle
    CI->>Main: xvfb-run cargo run --release --locked -- --check scroll
    Main->>View: load seeded fixture, realise window, apply step
    View->>View: snapshot_layer BelowText draws desk and sheets from line_yrange
    Main->>View: render widget to texture after frame clock after-paint
    Main->>Oracle: RGBA rows, expected head space and pads
    Oracle-->>Main: sheet edge rows and first and last ink rows per chapter
    Main->>CI: one EvidenceRecord JSON line, exit 0 on pass
    Note over Main,Guard: boundary-edits scenario
    Main->>View: select across a chapter separator, press Delete
    View->>Guard: delete-range before default handler
    Guard->>Core: clone.replace start end with empty text
    Core-->>Guard: Ok caret, chapters kept
    Guard->>View: stop default emission, delete each chapter segment in the same user action
    Main->>Core: project text equals buffer text
```

Experiment (b), sandbox smoke:

```mermaid
sequenceDiagram
    participant CI as publish-offline-spike.yml
    participant FB as flatpak-builder
    participant SB as PublishProbe sandbox, network unshared
    participant Probe as stesura-publish-probe
    participant Typst as /app/bin/typst
    participant Host as poppler-utils on host
    CI->>FB: download-only, Typst archive verified by sha256
    CI->>FB: disable-download offline build with vendored crates
    CI->>SB: flatpak run --unshare=network net-check
    SB->>Probe: net-check
    Probe-->>CI: exit 0 only if a TCP connect fails
    CI->>SB: export chapter.typ to the app data dir
    Probe->>Typst: compile, ignore system fonts, root fixtures, temp output
    Typst-->>Probe: exit status and stderr
    Probe->>Probe: check PDF header, fsync, hard-link without clobber, remove temp
    Probe-->>CI: EvidenceRecord, exit 0
    CI->>Host: pdfinfo pages, pdffonts emb yes, pdftotext content
    CI->>SB: spell spell-mixed.txt with it_IT and personal words
    Probe-->>CI: one misspelling record and a summary
```

Experiment (c), preedit and AT-SPI readback:

```mermaid
sequenceDiagram
    participant Drv as atspi_readback.py
    participant App as text-input-a11y probe
    participant W as ProbeTextWidget
    participant IM as ScriptedImContext
    participant AT as AT-SPI registry
    App->>W: new with injected IM context
    App->>IM: emit preedit-start, preedit-changed
    IM->>W: preedit string, attributes, cursor
    W->>W: draw preedit inline at caret, model unchanged
    App->>IM: emit retrieve-surrounding
    W->>IM: set_surrounding_with_selection text, byte caret, byte anchor
    App->>IM: emit commit then preedit-end
    W->>W: model insert, update_caret_position, update_contents
    App-->>Drv: stdout ready step k with expected caret and text length
    Drv->>AT: Text.get_text and get_caret_offset on the widget
    AT->>W: AccessibleText contents and caret position
    W-->>AT: text and caret in characters
    Drv->>Drv: compare with expected, record mismatch
    Drv-->>App: stdin next
```

### 4.3 Data flow

#### 4.3.1 Experiment (a): chapter sheets on GtkTextView

1. `fixture::book(seed)` builds `Vec<stesura_core::manuscript::ChapterText>` (100 chapters, exactly 150,000 words, deterministic xorshift, no `rand` dependency) and titles kept **beside** the chapters, never in the prose. `Manuscript::new` validates it; `project()` gives the buffer text and spans.
2. `ChapterSheetView` loads `Projection.text` into the buffer, creates one left-gravity mark at each span start and tags each chapter's first line with the chapter-head tag. Zoom is a **layout scale** (font size, `page.width`, pads and head space × zoom; steps 50, 75, 100, 125, 150, 200 % per bible §4.4), not a render transform, so wrapping changes and FR-04's negative case is real. Width below `page.width + 2 × 24 px` narrows the sheet and reduces `page.pad-x` to 24 px (bible §4.4).
3. Every frame, the below-text layer draws, for each chapter intersecting the visible rectangle, the **sheet** from (first line top − head space − `page.pad-top`) to (last line bottom + `page.pad-bottom`) with `page.sheet` fill and `page.sheet-edge` shadow on the `page.desk`. `TitleOverlays` are repositioned from the same extents.
4. Checks render the realised widget to a texture (GSK renderer forced to `cairo` for determinism, recorded), and `pixel_oracle` finds sheet edge rows by colour transition and ink rows by `page.ink`-coloured pixels. Misalignment = |observed edge − (observed ink row ∓ expected head space and pad)|; pass when ≤ 1 logical px (OQ-02). This oracle is independent of the drawing code's own geometry. Scroll checks also require that consecutive frames move every edge by exactly the scroll delta ± 1 px ("no jumps").
5. Boundary edits go through `BoundaryGuard` (§4.2). At the end of each scenario the buffer text must equal the mirror's `project().text` and the chapter count must equal 100.
6. Latency: an `EventControllerKey` in capture phase on the window stamps t0 (`glib::monotonic_time`); the next `after-paint` of the frame clock stamps t1. `xdotool type` sends 500 characters into chapter 50, 3 runs, release profile only; `latency_stats` reports p50/p95/max. Hardware is read from `/proc/cpuinfo` and `nproc`. Labelled *automated, Xvfb*; never presented as Wayland evidence.
7. IME: automated preedit through the real `GtkIMContextSimple` path (`GTK_IM_MODULE=gtk-im-context-simple`, `xdotool key dead_grave e`) proves the in-editor preedit and commit path and the chapter-boundary case; IBus preedit on real GNOME 50 Wayland is **manual**.
8. Accessibility: `atspi_readback.py` under `dbus-run-session` with `at-spi-bus-launcher` reads `GtkTextView`'s accessible text and caret, and the title overlays' role and name. Labelled *automated AT-SPI, Xvfb, no Orca*. Orca is **manual** or **not tested**.

#### 4.3.2 Experiment (b): Typst PDF and Italian spelling in the offline Flatpak

1. `spikes/publish-offline/flatpak/prepare.sh` vendors the probe's locked crates (same mechanism as `flatpak/prepare.sh`, own paths). flatpak-builder downloads only the Typst archive (sha256-verified), then builds offline with `cargo build --frozen --release`.
2. In the sandbox (`flatpak run --user --unshare=network`): `net-check` proves no network; `export` compiles `/app/share/stesura-publish-probe/fixtures/chapter.typ` (432 × 648 pt pages, three sections separated by explicit page breaks, so the expected page count is 3 regardless of font metrics) into `$XDG_DATA_HOME/probe-out/manuscript.pdf`, visible on the host under `~/.var/app/io.github.paolo_santucci.Stesura.PublishProbe/data/probe-out/`.
3. The host checks the PDF with poppler-utils: `Pages: 3`, page size, every `pdffonts` row `emb = yes`, every font name in the Typst-embedded set, `pdftotext` contains the Italian fixture sentence. `font-request.typ` asks for a font that exists in the runtime but is not bundled; its PDF must not list that font (system fonts ignored) and the probe reports Typst's "unknown font family" warning.
4. Failure paths in the sandbox: second export to the same destination exits 2 and the file's sha256 is unchanged; `--typst /app/bin/typst-missing` exits 3; `slow.typ` with `--timeout-ms 500` exits 4 and leaves no destination and no `.partial` file. Cancellation and invalid output are covered by host-side Rust tests with fake Typst executables (shell scripts in a temp dir).
5. Spelling: `spell` reads `spell-mixed.txt` (exactly one misspelled Italian word), `spell-correct.txt` (accents, elisions with ’ and ', «») and `personal-words.txt`, loads the dictionary from the explicit stem, normalises U+2019 to U+0027 for lookup only, and prints one JSON line per misspelling (scalar offsets into the original text) plus a summary with `words_checked`. A summary with `words_checked == 0` is never a pass.
6. The verdict copies the Typst version (`typst --version` inside the sandbox), the `spellbook` version from `Cargo.lock`, the dictionary path, its licence as read from the runtime or module metadata, and states MC-02 in one sentence.

#### 4.3.3 Experiment (c): IME and accessible text for a custom widget

1. `text_model::TextModel` holds the text, caret and selection anchor as scalar offsets. GTK's IM surrounding API takes UTF-8 **byte** indices and `delete-surrounding` takes **character** offsets relative to the caret; `AccessibleText` uses **character** offsets. All conversions live in `text_model` and are unit-tested GTK-free (accents, combining sequences, astral emoji).
2. `ProbeTextWidget` owns a `pango::Layout` of model text with the **preedit spliced in at the caret for display only**; the model and the accessible contents never contain preedit. It calls `im.set_client_widget`, `im.focus_in/out`, `im.set_cursor_location` (caret rectangle in widget coordinates) and routes key events through `EventControllerKey::set_im_context`.
3. After every model change it calls `update_caret_position()`, `update_contents(change, start, end)` and `update_selection_bound()` so AT-SPI clients get change notifications.
4. Automated runs: `--check preedit` and `--check surrounding` use `ScriptedImContext`; `--check dead-key` uses the real `IMMulticontext` with `gtk-im-context-simple` under Xvfb; `--a11y-probe` with `atspi_readback.py` reads text, caret and selection at ≥ 10 sampled offsets (NFR-04). Manual: IBus (a composing engine plus `ibus-typing-booster`, which uses surrounding text) and Orca on real GNOME 50 Wayland, recorded only if performed.

#### 4.3.4 Time boxes (attempt budgets) and stop rules

| Exp. | Budget declared in the verdict header | Stop rule (stop, keep the results reached, record the reason) |
|------|---------------------------------------|---------------------------------------------------------------|
| (a) | Two drawing strategies: S1 below-text layer + head-space tag + title overlays; S2 the same with draw-only titles (T2). Each strategy runs the full check suite once per fix attempt, at most 3 fix attempts per strategy. | Any Must criterion still failing after S1 and S2; or a pass needs a change under `src/` or `crates/`, GTK private API or `unsafe`. Outcome FAIL → ADR + plan §8 (FR-13). |
| (b) | Typst process mode once; spelling attempt 1 (runtime dictionary), attempt 2 (bundled checksummed dictionary) only if attempt 1 finds no file; `zspell` only if `spellbook` cannot parse `it_IT.aff`; Typst library mode only if process mode fails a Must criterion. | A pass needs a new `finish-args` entry, network at run time or after `prepare.sh`, or an unchecksummed source. Outcome FAIL with the blocking reason (FR-22). |
| (c) | One widget; IM paths: scripted context, `gtk-im-context-simple`; one AT-SPI readback suite; one manual session. | gtk4-rs 0.11 lacks a binding needed for `AccessibleText` or `IMContext` subclassing that cannot be used without `unsafe` FFI; or a part cannot be shown on GTK 4.22. Outcome ALTERNATIVE (hidden `GtkTextView` accessibility proxy) → ADR needing owner approval, else FAIL (FR-26). |

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

There are no network endpoints. The contracts are the spike CLIs (what CI and the verdicts call), the Rust interfaces the experiments test, and the evidence and verdict formats. All are experiment-local and carry no compatibility promise beyond M3.

### 5.1 New or changed API endpoints

#### 5.1.1 Common CLI rules (all three spikes)

```
Invocation:  cargo +stable run --locked [--release] -- <mode> [args]
             (b) inside the sandbox: flatpak run --user --unshare=network
                 --command=stesura-publish-probe io.github.paolo_santucci.Stesura.PublishProbe <mode> [args]
Stdout:      zero or more EvidenceRecord JSON lines (§5.2.1), nothing else
Stderr:      human diagnostics only
Exit codes:  0 pass · 1 check failed (criterion fail) · 64 usage error
             · 69 environment unavailable (no a11y bus, GTK floor not met)
             · mode-specific codes below
Rule:        a mode never exits 0 without having printed its EvidenceRecord with result "pass".
             Exit 69 is recorded as "not tested", never as pass.
```

#### 5.1.2 Experiment (a) `chapter-sheets`

```
--smoke                          realise the view on the fixture, print versions, exit 0
--check <scenario> [--zoom <pct>] [--width <px>]
    scenario ∈ scroll | resize | zoom | boundary-edits | empty-trailing | large | titles
    Response: EvidenceRecord{criterion: A-SCROLL|A-RESIZE|A-ZOOM|A-BOUNDARY|A-EMPTY-TRAILING|A-LARGE|A-TITLES,
              metrics: {max_misalignment_px: f64, frames: u32, max_edge_jump_px: f64,
                        chapters_checked: u32, buffer_equals_projection: bool, title_chars_in_buffer: u32}}
    Errors:   1 misalignment > 1 px, edge jump, buffer ≠ projection, title character in buffer
              69 floor not met (gtk < 4.22 or libadwaita < 1.9)
--latency                       requires --release build; reads key timings while xdotool types
    Response: EvidenceRecord{criterion: A-LARGE-LATENCY, metrics: {p50_ms, p95_ms, max_ms, samples: u32,
              profile: "release", cpu: String, nproc: u32}}
    Errors:   1 p95 ≥ 50 ms · 64 debug build (refuses, so debug and release are never compared)
--check ime-dead-key            GTK_IM_MODULE=gtk-im-context-simple; criterion A-IME-AUTO
    metrics: {preedit_seen: bool, committed_once: bool, separator_kept: bool}
--a11y-probe                    stepwise caret placement for atspi_readback.py; criterion A-ORCA-ATSPI
--manual                        opens the window for the owner's real-session checks; prints nothing on stdout
```

Rust interfaces (GTK-free part, unit-tested with `--no-default-features`):

```rust
pub mod fixture {
    pub struct FixtureBook { pub chapters: Vec<stesura_core::manuscript::ChapterText>, pub titles: Vec<String> }
    /// Deterministic for a given seed. 100 chapters, exactly 150_000 words, chapter 37 empty,
    /// last chapter empty. Titles contain accents, «» and 🌱 and are never part of the prose.
    pub fn book(seed: u64) -> FixtureBook;
}
pub mod sheet_geometry {
    pub struct Tokens { pub width: f64, pub pad_x: f64, pub pad_top: f64, pub pad_bottom: f64, pub head_above_em: f64, pub head_below_em: f64 }
    pub struct LineExtent { pub top: f64, pub bottom: f64 }            // window coordinates, logical px
    pub struct SheetRect { pub x: f64, pub top: f64, pub width: f64, pub bottom: f64 }
    /// The zoom factor is in [0.5, 2.0]; the viewport width applies the bible §4.4 narrow rule.
    pub fn sheet_rect(first: LineExtent, last: LineExtent, tokens: &Tokens, em_px: f64, zoom: f64, viewport_width: f64) -> SheetRect;
}
pub mod pixel_oracle {
    pub struct Rgba<'a> { pub data: &'a [u8], pub width: usize, pub height: usize, pub stride: usize }
    pub struct ObservedChapter { pub sheet_top: usize, pub sheet_bottom: usize, pub first_ink: usize, pub last_ink: usize }
    pub enum OracleError { NoSheetFound, InkOutsideSheet { row: usize }, UnevenBuffer }
    pub fn observe(image: &Rgba<'_>, sheet: [u8; 3], desk: [u8; 3], ink: [u8; 3]) -> Result<Vec<ObservedChapter>, OracleError>;
}
pub mod latency_stats {
    pub struct Summary { pub p50_ms: f64, pub p95_ms: f64, pub max_ms: f64, pub samples: usize }
    /// None for an empty sample set (never a pass).
    pub fn summarise(samples_us: &[i64]) -> Option<Summary>;
}
```

GUI part (behind `gui`): `ChapterSheetView::new(book: &FixtureBook, tokens: Tokens) -> Self`; `set_zoom(&self, factor: f64)`; `BoundaryGuard::attach(buffer: &gtk::TextBuffer, mirror: Rc<RefCell<Manuscript>>, starts: Vec<gtk::TextMark>)` (weak references in closures; the `RefCell` borrow is taken and dropped inside each handler, never held across a nested buffer edit).

#### 5.1.3 Experiment (b) `stesura-publish-probe`

```
net-check
    Response: EvidenceRecord{criterion: B-OFFLINE, metrics: {connect_attempted: "1.1.1.1:443", timeout_ms: 2000, connected: false}}
    Errors:   1 connection succeeded (sandbox not offline)

export --source <file.typ> --destination <file.pdf> [--typst <abs path>=/app/bin/typst]
       [--font-dir <dir>]... [--timeout-ms <u64>=60000]
    Response: EvidenceRecord{criterion: B-EXPORT, metrics: {bytes: u64, elapsed_ms: u64, typst_version: String,
              warnings: [String], mode: "process"}}
    Errors:   2 DestinationExists     destination present before or at publication (file untouched)
              3 TypstNotFound         --typst path missing or not executable
              4 TimedOut              child killed and reaped, temp removed
              5 Cancelled             (library/test path; the CLI has no interactive cancel)
              6 TypstFailed           non-zero exit; last 4 KiB of stderr on stderr
              7 InvalidOutput         output lacks the "%PDF-" header; temp removed
              1 Io                    any other filesystem error, with the path

spell --text <file> --dictionary <stem> [--personal-words <file>]
    stem: path without extension; <stem>.aff and <stem>.dic must both exist
    Response: one line per misspelling {criterion: B-SPELL, word: String, start: usize, end: usize}
              (scalar offsets into the original text) + EvidenceRecord{criterion: B-SPELL-SUMMARY,
              metrics: {flagged: u32, words_checked: u32, dictionary: String, checker: "spellbook <ver>"}}
    Errors:   10 DictionaryMissing   either file absent
              11 DictionaryInvalid   checker refused the affix or dictionary file (reason on stderr)
              12 TextUnreadable      text not UTF-8 or unreadable
    Rule:     exit 0 means "ran"; pass or fail of B-SPELL-FLAG and B-SPELL-CORRECT is decided by the
              workflow comparing flagged words with the fixture's expected list, and words_checked > 0.
```

Rust interfaces:

```rust
pub mod typst_process {
    pub struct ExportRequest {
        pub typst: PathBuf,            // absolute; never looked up on PATH
        pub source: PathBuf,           // its parent directory is passed as --root
        pub font_dirs: Vec<PathBuf>,   // may be empty; --ignore-system-fonts is always passed
        pub destination: PathBuf,
        pub timeout: Duration,
    }
    #[derive(Clone, Default)]
    pub struct CancelFlag(Arc<AtomicBool>);   // cancel(&self); polled while waiting for the child
    pub struct ExportReport { pub destination: PathBuf, pub bytes: u64, pub elapsed: Duration, pub warnings: Vec<String> }
    pub enum ExportError {
        DestinationExists(PathBuf), TypstNotFound(PathBuf), Spawn(io::Error), TimedOut(Duration),
        Cancelled, TypstFailed { code: Option<i32>, stderr_tail: String }, InvalidOutput, Io { path: PathBuf, source: io::Error },
    }
    /// Writes to a unique temporary file in the destination's directory, verifies the PDF header,
    /// fsyncs, publishes with a hard link that fails if the destination exists, fsyncs the directory
    /// and removes the temporary file on every path. Never overwrites.
    /// # Errors  every variant above; on any error no destination file is created or changed.
    pub fn export_pdf(request: &ExportRequest, cancel: &CancelFlag) -> Result<ExportReport, ExportError>;
    pub fn typst_version(typst: &Path) -> Result<String, ExportError>;
}
pub mod spelling {
    pub struct Misspelling { pub word: String, pub start: usize, pub end: usize }   // scalar offsets
    pub struct PersonalWords(HashSet<String>);                                       // exact match after ’ → ' normalisation
    pub enum SpellError { DictionaryMissing(PathBuf), DictionaryInvalid { path: PathBuf, reason: String }, Io { path: PathBuf, source: io::Error } }
    pub fn load_dictionary(stem: &Path) -> Result<spellbook::Dictionary, SpellError>;
    /// Words are maximal runs of alphabetic scalars joined by internal ' or ’. An elided token
    /// ("l’età") is accepted if the whole token is correct, or if its prefix up to and including
    /// the apostrophe and its remainder are each correct. Returns the misspellings and the word count.
    pub fn check(text: &str, dictionary: &spellbook::Dictionary, personal: &PersonalWords) -> (Vec<Misspelling>, usize);
}
```

#### 5.1.4 Experiment (c) `text-input-a11y`

```
--check preedit       ScriptedImContext; criterion C-PREEDIT
    metrics: {preedit_drawn_at_caret: bool, attributes_applied: bool, cancel_leaves_model: bool, committed_once: bool}
--check surrounding   criterion C-SURROUNDING
    metrics: {surrounding_matches: u32, samples: u32, delete_clamped: bool, outside_text_unchanged: bool}
--check dead-key      real IMMulticontext, gtk-im-context-simple, Xvfb; criterion C-PREEDIT (real-IM-path part)
--a11y-probe          with atspi_readback.py; criterion C-ATEXT
    Errors: 69 no accessibility bus (recorded as not tested)
--manual              window for IBus and Orca checks; nothing on stdout
```

```rust
pub mod text_model {
    pub struct TextModel { text: String, caret: usize, anchor: usize }   // scalar offsets, caret and anchor ≤ len
    pub enum EditError { OutOfRange { offset: usize, len: usize } }
    impl TextModel {
        pub fn insert_at_caret(&mut self, s: &str) -> std::ops::Range<usize>;          // inserted scalar range
        pub fn set_caret(&mut self, offset: usize, extend: bool) -> Result<(), EditError>;
        /// Text, caret byte index and anchor byte index, as GTK's surrounding API expects.
        pub fn surrounding(&self) -> (String, usize, usize);
        /// Offset and count are in characters relative to the caret, as GTK delivers them.
        /// Out-of-text parts are clamped; returns the removed scalar range, or None when nothing remains.
        pub fn delete_surrounding(&mut self, offset: i32, n_chars: i32) -> Option<std::ops::Range<usize>>;
        pub fn slice(&self, start: usize, end: usize) -> &str;                         // scalar offsets
        pub fn len(&self) -> usize;
    }
    pub fn scalar_to_byte(text: &str, scalar: usize) -> Option<usize>;
    pub fn byte_to_scalar(text: &str, byte: usize) -> Option<usize>;                   // None inside a scalar
}
```

GUI: `ProbeTextWidget::new(im: gtk::IMContext) -> Self` (role `gtk::AccessibleRole::TextBox`, multiline); `impl AccessibleTextImpl`: `contents(start, end)`, `contents_at(offset, granularity)`, `caret_position()`, `selection()`, `default_attributes()`, `attributes(offset)`, `extents(start, end)` where available in gtk4-rs 0.11. `ScriptedImContext` (test-only GObject subclass of `gtk::IMContext`): implements `preedit_string` from a scripted (String, `pango::AttrList`, i32) and records `set_surrounding_with_selection` calls; the check driver emits its signals.

#### 5.1.5 Shared Python tools (`spikes/m3-common/`)

```
atspi_readback.py --app-name <name> --role <text|heading>
    Protocol: the app prints {"step": k, "caret": n, "text_len": l, "selection": [a, b]} and waits;
              the driver reads AT-SPI (Atspi.Text.get_text, get_caret_offset, get_selection),
              writes "next" on the app's stdin; after the last step it prints EvidenceRecord{criterion:
              A-ORCA-ATSPI | C-ATEXT, kind: "automated", metrics: {samples, mismatches, includes: ["accent", "grapheme", "astral"]}}
    Errors:   69 registry unreachable or application not found within 10 s → not tested
              1 any mismatch
verdict_lint.py <VERDICT.md> --experiment a|b|c [--final]
    Errors:   1 schema violation (each printed); with --final, outcome PENDING is a violation
```

### 5.2 Data model changes

No persisted product data, manifest format, Markdown or TOML schema changes. New artefacts only.

#### 5.2.1 EvidenceRecord (JSON Lines, `spikes/m3-common/evidence_schema.json`)

```
Record: EvidenceRecord
+ schema: "stesura.m3.evidence/1"
+ experiment: "a" | "b" | "c"
+ criterion: string            (IDs in §5.2.3)
+ result: "pass" | "fail"      (tools never emit "not tested"; exit 69 is recorded by hand as not tested)
+ kind: "automated"            (manual results exist only in VERDICT.md)
+ environment: { gtk?: string, adw?: string, rustc: string, typst?: string, checker?: string,
                 backend: "x11-xvfb" | "flatpak-sandbox" | "wayland", renderer?: string,
                 profile: "debug" | "release", commit: string, runner: string }
+ metrics: object              (mode-specific, §5.1)
+ detail: string               (at most 200 characters, no paths outside the repository or sandbox)
Uploaded as the workflow artifact "m3-<exp>-evidence" (evidence.jsonl plus PDFs for (b)).
Migration: n/a (new file) · Backfill: no · Downtime: none
```

#### 5.2.2 Verdict record (`spikes/<exp>/VERDICT.md`)

```
Header table (all required, non-empty):
  Date (YYYY-MM-DD) · Experiment (a|b|c) · Parent criteria (spec §6.1 phase 3(x), MC-0n)
  · Commit (exact SHA evaluated) · GTK / Libadwaita · Other versions (rustc; Typst; checker crate and version;
  dictionary path and licence) · Backend and renderer · Build profile · Time box (attempt budget, §4.3.4)
  · Stop rule · Stop rule hit (no | yes: reason) · Outcome (PENDING | PASS | FAIL | ALTERNATIVE)

Criteria table, one row per criterion ID of the experiment, each ID exactly once:
  | Criterion | FR | Kind | Result | Evidence | Notes |
  Kind   ∈ automated | manual | not tested
  Result ∈ pass | fail | not tested         (Kind "not tested" ⇔ Result "not tested")
  Evidence: automated → CI run URL + artifact + criterion line, or "local: <command>" (marked not CI-verified);
            manual → performer, date, session (GNOME version, Wayland or X11, IM engine, Orca version)

## Decision        one sentence: "MC-0n: pass|fail|alternative because …"
## Consequences    ADR link and plan §8 line, or "none"
## History (not evidence)   earlier results such as 2026-12-07; never cited in the Evidence column

Outcome rules (checked by verdict_lint.py --final):
  PASS        every Must criterion Result = pass, except rows explicitly allowed to be "not tested" below
  FAIL        any Must criterion fail or not tested without that allowance
  ALTERNATIVE (c) only: Consequences links an ADR whose Status is "Approved"
  Allowance:  A-ORCA-MANUAL, A-IME-MANUAL and C-MANUAL may be "not tested" when the Notes state the path
              and the reason; the verdict then says the manual part is outstanding (FR-10 asks for the path).
```

#### 5.2.3 Criterion IDs

| Exp. | Criterion | Parent §6.1 / FR |
|------|-----------|------------------|
| (a) | A-BUILD (FR-01), A-SCROLL (FR-02), A-RESIZE (FR-03), A-ZOOM (FR-04), A-BOUNDARY (FR-05), A-EMPTY-TRAILING (FR-06), A-LARGE + A-LARGE-LATENCY (FR-07, NFR-01), A-TITLES (FR-08), A-IME-AUTO + A-IME-MANUAL (FR-09), A-ORCA-ATSPI + A-ORCA-MANUAL (FR-10), A-CANON (FR-11, Should) | scroll, resize, zoom, boundary edits, empty and trailing chapter, 150,000-word fixture, titles outside the buffer, IME preedit, Orca path |
| (b) | B-OFFLINE, B-EXPORT (FR-14), B-FONTS (FR-15), B-PINNED (FR-16), B-FAILURE (FR-17, Should), B-SPELL-FLAG (FR-18), B-SPELL-CORRECT (FR-19), B-DICT-SOURCE (FR-20, Should), B-RECORD (FR-21), B-PERMISSIONS (FR-22) | sandbox export with embedded fonts, offline misspelling flagged |
| (c) | C-PREEDIT (FR-23), C-SURROUNDING (FR-24), C-ATEXT (FR-25, NFR-04), C-MANUAL (FR-26) | preedit, surrounding text, accessible text |

#### 5.2.4 Manifests and configuration

```
File: Cargo.toml (root)
~ [workspace].exclude: ["spikes/native-pagination"]
      → ["spikes/native-pagination", "spikes/chapter-sheets", "spikes/publish-offline", "spikes/text-input-a11y"]
  (additive; not breaking; no member, dependency or lockfile change)

File: spikes/publish-offline/flatpak/io.github.paolo_santucci.Stesura.PublishProbe.json (new)
+ id: io.github.paolo_santucci.Stesura.PublishProbe
+ runtime / runtime-version / sdk / sdk-extensions: equal to the production manifest
+ finish-args: equal (as a set) to the production manifest      (asserted, FR-22)
+ module typst: buildsystem simple; source {type: archive, url: <Containerfile URL for TYPST_VERSION>,
                sha256: <Containerfile TYPST_SHA256>, only-arches: [x86_64]};
                build-commands: ["install -Dm755 typst /app/bin/typst"]
+ module dictionary-it (attempt 2 only): {type: archive or file, url, sha256} → /app/share/hunspell/
+ module stesura-publish-probe: same build-options env as production plus "cargo build --frozen --release";
                installs the binary and fixtures under /app/share/stesura-publish-probe/
Contract test spikes/publish-offline/tests/test_probe_manifest.py asserts: finish-args equality, runtime equality,
  every non-dir source has sha256, Typst URL and sha256 equal the Containerfile ARGs, no "--share=network",
  CARGO_NET_OFFLINE == "true", "--frozen" present, no fixture imports a Typst package ("@preview").

Workflows (new): one concurrency group per workflow and ref, cancel-in-progress; permissions contents: read;
  no unchecksummed download step (NFR-02).
```

```
Migration: none for product data (no persisted format touched); reversible (delete the spikes and the three exclude entries)
Backfill:  no
Downtime:  none
```

#### 5.2.5 ADR and plan §8 entry (conditional)

```
File: docs/decisions/ADR-15-<slug>.md     (next free number; the first ADR creates docs/decisions/)
  Title · Status (Proposed | Approved by the owner, date) · Date · Requirements (parent FR-15 or FR-28; D-05)
  · Context (failed or undemonstrable criterion IDs, link to VERDICT.md and run) · Decision
  · Alternatives considered · Consequences (M6 / phase 10 scope; for an (a) fail, (c) results become M6 input)
Plan §8 line (lp-20261217-stesura-1-0-plan.md):
  - YYYY-MM-DD — SP sp-20261220-m3-risk-experiments — <what changed> — <impact on plan>
DEVELOPMENT.md: link to the ADR in the M3 checkpoint (parent OQ-18).
```

### 5.3 Events / Messages (if applicable)

GTK signals the experiments depend on. In-process, single GTK main thread.

```
Event: GtkTextBuffer::delete-range / insert-text        (experiment a)
Payload: iters (start, end) / (location, text)
Producer: GtkTextView key and clipboard paths, scripted check driver
Consumers: BoundaryGuard (normal handler, runs before the RUN_LAST default)
Ordering: GTK emission order; nested emissions from the guard's own per-chapter deletes are single-chapter
          and pass straight through. Iters received are not used after any nested edit.
Idempotency: not required; each emission is one edit. Mirror equality is asserted at scenario end.

Event: GtkIMContext preedit-start / preedit-changed / preedit-end / commit / retrieve-surrounding / delete-surrounding
Payload: commit(text) · delete-surrounding(offset: i32 chars, n_chars: i32) · others none (state read via preedit_string)
Producer: IMMulticontext (real IM) or ScriptedImContext (automated)
Consumers: ProbeTextWidget (c); GtkTextView internals (a)
Ordering: any order must be handled: commit may arrive while a preedit is active, before or after preedit-end
          (IBus behaviour); preedit-changed with an empty string clears the preedit.
Idempotency: commit is applied exactly once per emission; a repeated preedit-changed with the same string is a no-op.

Event: AccessibleText change notifications (update_caret_position, update_contents, update_selection_bound)
Payload: change kind, scalar range
Producer: ProbeTextWidget after each model change (c)
Consumers: GTK's AT-SPI backend, then AT-SPI clients (atspi_readback.py, Orca)
Ordering: emitted after the model is updated, in the same main-loop iteration as the change.
Idempotency: clients re-read contents; duplicate notifications are harmless.
```

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

UI states use the bible §6.4 **Manuscript page** vocabulary (state *Default*: sheet on the desk, caret in `page.ink`). The canon defines no state for an empty chapter, no drop-cap mechanism compatible with `GtkTextView`, and no order between page padding and chapter head; those are flagged below and go to the verdict's A-CANON row (FR-11).

<!-- CANON GAP: §6.4 Manuscript page has no state for an empty chapter (sheet height, chapter head only). Experiment (a) draws the chapter head space plus page.pad-top and page.pad-bottom around one empty line; the verdict records it under A-CANON for an owner decision. -->
<!-- CANON GAP: type.dropcap.lines (3 lines, first paragraph) cannot be laid out by GtkTextView: a drop cap needs text to flow around a multi-line glyph box. Experiment (a) does not draw one and records it under A-CANON with a decision (custom drawing over the first lines, or no drop cap in the continuous view). -->
<!-- CANON GAP: bible §4.4 page.pad-top / pad-bottom and §4.3 type.chapter-head (4 em above) both claim the space before a chapter's first line; their order is unspecified. Experiment (a) uses pad-top, then 4 em, then the title, then 2 em, and records the choice under A-CANON. -->

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | **Empty state (a):** an empty chapter between two non-empty chapters (fixture chapter 37). | The sheet spans chapter head + `page.pad-top` + one empty line + `page.pad-bottom`; it does not collapse or overlap its neighbours; the caret can be placed in it and typing extends the sheet (A-EMPTY-TRAILING). The look is a canon gap (above). |
| EC-02 | **Empty state (a):** the last chapter is empty (trailing). | Its sheet is drawn after the last separator; typing a letter grows it to cover the new line; the desk below stays `page.desk`. |
| EC-03 | **Empty state (b):** a spell input with no words, or a dictionary that loads but checks nothing. | `words_checked == 0` makes the workflow fail the criterion; "0 misspellings" is never a pass on its own (FR-18 negative). |
| EC-04 | **Empty state (c):** the widget has no text. | AT-SPI returns "" and caret 0; `surrounding()` returns ("", 0, 0); `delete_surrounding` returns None and emits no change notification. |
| EC-05 | **Error state (a, c):** runner libraries below the floor (GTK < 4.22 or Libadwaita < 1.9). | The workflow's pkg-config gate fails before any check; a local run exits 69 and that host cannot supply a pass. |
| EC-06 | **Error state (a):** a scrollbar drag to the end before lines below are validated (GtkTextView validates lazily). | The check samples every frame from the jump until idle validation ends. A frame whose edge differs from the validated position by > 1 px is reported in `max_edge_jump_px` and is a fail (FR-02 negative), not hidden by waiting. |
| EC-07 | **Error state (a):** a cross-chapter delete the guard cannot express as per-chapter deletions, or core `replace` returns an error. | The default emission is stopped, the buffer is unchanged, the rejection is counted, and A-BOUNDARY fails if a legal edit was rejected. No silent buffer/mirror divergence: the scenario-end equality check always runs. |
| EC-08 | **Error state (a):** IME commit while a preedit is active at a chapter boundary. | Commit inserts once into the chapter before the separator; the separator is kept; result labelled automated (`gtk-im-context-simple`) or manual (IBus). |
| EC-09 | **Error state (b):** Typst binary missing or not executable. | `TypstNotFound`, exit 3, no destination file; never a silent pass (FR-14 negative). |
| EC-10 | **Error state (b):** Typst exits non-zero, produces a non-PDF, or times out. | `TypstFailed` (6), `InvalidOutput` (7) or `TimedOut` (4); child killed and reaped; the temporary file is removed on every path; destination absent. |
| EC-11 | **Error state (b):** destination already exists. | `DestinationExists` (2) before spawning Typst; the file's sha256 is unchanged (FR-17). |
| EC-12 | **Error state (b):** the fixture requests a font present in the runtime but not bundled. | With `--ignore-system-fonts` the font is not used: `pdffonts` does not list it, every listed font is `emb = yes` and in the Typst-embedded set, and the warning is reported (FR-15 negative). |
| EC-13 | **Error state (b):** `it_IT.aff` or `it_IT.dic` absent from the runtime. | `DictionaryMissing` (10); attempt 1 is recorded as fail with the path; attempt 2 (bundled, checksummed) is the only permitted next step (§4.3.4). |
| EC-14 | **Error state (b):** the checker cannot parse `it_IT.aff`. | `DictionaryInvalid` (11) with the reason; `zspell` is tried once; if it also fails, B-SPELL-FLAG is fail and the verdict updates OQ-14. |
| EC-15 | **Error state (b):** wrong sha256 for the Typst archive. | flatpak-builder `--download-only` on a copy of the manifest with a mutated hash fails; the workflow asserts that failure (FR-16 negative). |
| EC-16 | **Error state (b):** the sandbox can reach the network (unexpected leak). | `net-check` exits 1; B-OFFLINE fails and no other (b) result counts as offline evidence. |
| EC-17 | **Error state (b):** a pass would need a new permission (for example `--filesystem` to write the PDF). | Not done: output goes to the app's own data directory. If a permission were needed, B-PERMISSIONS is fail (FR-22). |
| EC-18 | **Error state (c):** `delete-surrounding` crossing the start or end of the text, or with negative `n_chars`. | Clamped to the text; nothing outside the requested range changes; no panic (FR-24 negative). A negative `n_chars` is treated as zero. |
| EC-19 | **Error state (c):** a byte index from GTK falls inside a multi-byte scalar. | `byte_to_scalar` returns None; the widget ignores the request and logs it; unit tests cover "è", "e" + U+0301 and "🌱". |
| EC-20 | **Error state (a, c):** no accessibility bus (plain Xvfb). | Exit 69; the row is `not tested` with the reason; never pass (FR-10 negative, NFR-05). |
| EC-21 | **Error state (c):** a gtk4-rs 0.11 binding for `AccessibleTextImpl` or `IMContextImpl` is missing. | Stop rule (§4.3.4): no `unsafe` workaround; outcome ALTERNATIVE with an ADR for the hidden `GtkTextView` proxy, or FAIL. |
| EC-22 | **Concurrency (a):** the guard's nested per-chapter deletes re-enter `delete-range`. | Nested emissions are single-chapter and pass through; the mirror's `RefCell` borrow is released before each nested edit, so there is no re-entrant borrow panic; checks run with `G_DEBUG=fatal-criticals` so an invalidated-iter critical fails the run. |
| EC-23 | **Concurrency (a):** typing while idle line validation is still running after a jump. | One of the 3 latency runs starts typing immediately after a jump; its samples count toward p95; edges are re-measured after validation. |
| EC-24 | **Concurrency (b):** two exports to the same destination at the same time (unit test with two threads). | Unique temporary names; publication by hard link without clobber means exactly one succeeds and the other returns `DestinationExists`; no temporary files remain. |
| EC-25 | **Concurrency (b):** cancel requested while Typst runs. | The waiting loop sees the flag, kills and reaps the child, removes the temporary file and returns `Cancelled` (unit test with a fake sleeping Typst). |
| EC-26 | **Concurrency (a, c):** AT-SPI queries arrive while the app waits for the driver's "next". | The app reads stdin through a GLib fd watch and never blocks the main loop, so AT-SPI calls are answered; the driver's 10 s timeout gives exit 69, not a hang. |
| EC-27 | **Concurrency (c):** commit arrives before preedit-end, or preedit-end arrives without commit. | Commit inserts once and clears the preedit; preedit-end without commit removes the preedit and leaves the model unchanged (FR-23 negative). |
| EC-28 | **Concurrency (CI):** two pushes to the same branch. | Each spike workflow has its own concurrency group with cancel-in-progress; a cancelled run is not evidence (AGENTS.md §5) and the verdict cites only completed runs on the exact SHA. |
| EC-29 | **Determinism (NFR-07):** the same check run 3 times. | Each alignment, (b) and (c) check step loops 3 times in CI with the same seed; any differing pass/fail fails the step. Latency values may vary; only the p95 threshold result must repeat. |
| EC-30 | **Evidence integrity:** a verdict row cites 2026-12-07 results, Xvfb alone for Orca or Wayland, or a synthetic commit for IME. | `verdict_lint.py` rejects a 2026-12-07 reference in the Evidence column and a manual row without performer and session; review rejects the rest (FR-29, NFR-05). |
| EC-31 | **Narrow window (a):** width below `page.width + 2 × 24 px` (bible §4.4). | The sheet fills the window with `page.pad-x` = 24 px; no edge is drawn through text (FR-03 negative). |
| EC-32 | **Zoom changes wrapping (a):** a zoom step that rewraps paragraphs. | Geometry is recomputed from the new line extents in the next frame; the pixel oracle checks the new extents (FR-04 negative). |

<!-- §6.2 Spec Impact omitted: the trigger does not fire. M3 produces experiments, verdicts and possibly ADRs; it changes no user-visible behaviour, public contract, declared limit or enumerated provider of the shipped product (spikes are not production code, parent §9). In addition docs/canon/spec/ does not exist, so no delta could be anchored. -->
<!-- §6.3 Help Impact omitted: no user-facing help, onboarding, FAQ or tutorial page documents any behaviour touched here. -->

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

- [ ] `fixture::book` — seed 1 yields exactly 100 chapters and exactly 150,000 words; chapter 37 and the last chapter are empty; `Manuscript::new` accepts the chapters; titles contain accents, «» and 🌱 and none appears in any chapter text (FR-07, FR-08, EC-01, EC-02)
- [ ] `fixture::book` — same seed twice gives byte-identical output, different seeds differ; the implementation has no `rand` dependency (NFR-07, EC-29)
- [ ] `sheet_geometry::sheet_rect` — at zoom 1.0 and width above `page.width + 2 × 24`, top = first.top − head_above − pad_top and bottom = last.bottom + pad_bottom + head space below, with exact numbers asserted for a hand-computed case (FR-02)
- [ ] `sheet_geometry::sheet_rect` — each zoom step 0.5, 0.75, 1.0, 1.25, 1.5, 2.0 scales width, pads and head space by the factor; failure path: zoom 0.4 and 2.1 are clamped to [0.5, 2.0] (FR-04, EC-32)
- [ ] `sheet_geometry::sheet_rect` — viewport width below `page.width + 2 × 24 px` yields a sheet as wide as the viewport with pad_x = 24 and no edge inside the text column (FR-03, EC-31)
- [ ] `sheet_geometry::sheet_rect` — an empty chapter (first == last, one empty line) gives height head space + pad_top + one line + pad_bottom, positive and not overlapping the neighbour rectangle computed from adjacent extents (FR-06, EC-01)
- [ ] `pixel_oracle::observe` — on a synthetic RGBA buffer with 3 sheets on desk colour, returns 3 chapters with the exact sheet_top, sheet_bottom, first_ink and last_ink rows (FR-02)
- [ ] `pixel_oracle::observe` — failure paths: a buffer with no sheet colour returns `NoSheetFound`; ink pixels outside any sheet return `InkOutsideSheet{row}`; a stride smaller than width × 4 or data too short returns `UnevenBuffer`; an edge off by 2 px is reported as 2, not rounded to 1 (FR-02, OQ-02)
- [ ] `pixel_oracle::observe` — a one-line empty sheet (no ink rows) is reported without a panic and without a phantom ink row (EC-01)
- [ ] `latency_stats::summarise` — samples 1..=100 ms in µs give p50 = 50 ms, p95 = 95 ms, max = 100 ms, samples = 100; a single sample gives p50 = p95 = max (FR-07)
- [ ] `latency_stats::summarise` — an empty slice returns None (never a pass); unsorted input gives the same result as sorted; a negative sample is rejected or ignored with the behaviour asserted (NFR-01, EC-03)
- [ ] `typst_process::export_pdf` — with a fake Typst script that writes "%PDF-1.7" content, returns `ExportReport` with bytes > 0, the destination exists with that content, and no temporary file remains in the directory (FR-14)
- [ ] `typst_process::export_pdf` — the fake Typst records its argv: it contains `--ignore-system-fonts`, `--root` equal to the source's parent directory, one `--font-dir` per requested directory, and is invoked by absolute path with a cleared environment (no PATH lookup) (FR-16, AD-03)
- [ ] `typst_process::export_pdf` — destination already exists: returns `DestinationExists` before the fake Typst is spawned (spawn marker file absent) and the destination sha256 is unchanged (FR-17, EC-11)
- [ ] `typst_process::export_pdf` — typst path missing, and path present but not executable: both return `TypstNotFound`; no destination or temporary file is created (EC-09)
- [ ] `typst_process::export_pdf` — fake Typst exits 1 with a long stderr: returns `TypstFailed{code: Some(1), stderr_tail}` with the tail at most 4 KiB and the last bytes preserved; destination absent, temp removed (EC-10)
- [ ] `typst_process::export_pdf` — fake Typst exits 0 but writes "not a pdf": returns `InvalidOutput`; destination absent, temp removed (EC-10)
- [ ] `typst_process::export_pdf` — fake Typst that sleeps 30 s with a 200 ms timeout: returns `TimedOut` within 2 s, the child is killed and reaped (no zombie, checked by pid), temp removed, destination absent (FR-17, EC-10)
- [ ] `typst_process::export_pdf` — `CancelFlag::cancel` called 100 ms into a sleeping fake Typst: returns `Cancelled`, child reaped, temp removed, destination absent; a flag already set before the call returns `Cancelled` without spawning (FR-17, EC-25)
- [ ] `typst_process::export_pdf` — two threads export to the same destination at once with a fake Typst: exactly one returns Ok and the other `DestinationExists`, the destination holds a complete valid file, no temporary file remains, repeated 20 times (EC-24)
- [ ] `typst_process::export_pdf` — destination directory not writable: returns `Io{path, source}` naming the directory; no partial file (EC-10)
- [ ] `typst_process::typst_version` — fake Typst printing "typst 0.13.1 (hash)" returns that string; a missing binary returns `TypstNotFound` (FR-21)
- [ ] `spelling::check` — with a small synthetic Hunspell dictionary pair (test-owned .aff/.dic), a text with one unknown word returns exactly that word with scalar offsets that slice back to the word in text containing «», 🌱 and accents; words_checked equals the number of words (FR-18)
- [ ] `spelling::check` — correct words with accents and elisions ("l’età", "l'età", "perché", "un’ora") return 0 misspellings; U+2019 is normalised to U+0027 for lookup only and the reported offsets index the original text (FR-19)
- [ ] `spelling::check` — an elided token whose prefix is valid but remainder is wrong ("l’etàx") is flagged as one word; a token the whole-token rule accepts is not split (FR-18, FR-19)
- [ ] `spelling::check` — a word in `PersonalWords` is not flagged, including when written with ’; a personal word that differs by case or one letter is still flagged (FR-19)
- [ ] `spelling::check` — empty text, whitespace only and digits only return (empty, 0); the caller treats words_checked == 0 as a non-pass (EC-03)
- [ ] `spelling::load_dictionary` — stem with .aff missing, and stem with .dic missing, both return `DictionaryMissing(path)` naming the absent file (EC-13)
- [ ] `spelling::load_dictionary` — an .aff with garbage content returns `DictionaryInvalid{path, reason}` with a non-empty reason and no panic; a truncated .dic likewise (EC-14)
- [ ] `text_model::TextModel::insert_at_caret` — inserting "è", "e\u{301}" and "🌱" advances the caret by 1, 2 and 1 scalars and returns the inserted scalar range; inserting "" returns an empty range and changes nothing (FR-23)
- [ ] `text_model::TextModel::set_caret` — offset equal to len is accepted; offset len + 1 returns `OutOfRange{offset, len}` and leaves caret and anchor unchanged; extend = true keeps the anchor (FR-25)
- [ ] `text_model::TextModel::surrounding` — for "aè🌱b" with caret after "è" returns the text, caret byte 3 and anchor byte 3; with a selection returns distinct caret and anchor bytes; empty model returns ("", 0, 0) (FR-24, EC-04)
- [ ] `text_model::TextModel::delete_surrounding` — offset -1, n_chars 2 over "aè🌱b" removes the expected scalar range and returns it; the text outside the range is byte-identical (FR-24)
- [ ] `text_model::TextModel::delete_surrounding` — requests crossing the start (offset -5), crossing the end (n_chars 99), with negative n_chars (treated as zero) and on an empty model return the clamped range or None, never panic, and never touch text outside the range (FR-24, EC-04, EC-18)
- [ ] `text_model::scalar_to_byte` / `byte_to_scalar` — round-trip at every scalar boundary of "aè e\u{301}🌱b"; a byte index inside "è", inside U+0301 and inside "🌱" returns None; an index beyond the end returns None (NFR-04, EC-19)
- [ ] `spikes/m3-common/verdict_lint.py` — a complete valid VERDICT.md passes for each experiment; a missing header field, a duplicated criterion ID, a missing criterion ID, Kind "not tested" with Result "pass", and Result outside {pass, fail, not tested} each fail with a message naming the row (FR-12, FR-27)
- [ ] `spikes/m3-common/verdict_lint.py` — an Evidence cell citing "2026-12-07" or the old RESULTS.md is rejected; a manual row without performer, date and session (GNOME version, backend, IM engine, Orca version) is rejected (FR-29, NFR-05, EC-30)
- [ ] `spikes/m3-common/verdict_lint.py --final` — outcome PENDING is a violation; PASS with a Must criterion "not tested" is a violation except A-ORCA-MANUAL, A-IME-MANUAL, C-MANUAL with Notes stating path and reason; ALTERNATIVE without a linked ADR whose Status is "Approved" is a violation (FR-13, FR-26)
- [ ] `spikes/m3-common/verdict_lint.py` — a verdict whose header lacks the time box, the stop rule or "Stop rule hit" is rejected; "Stop rule hit: yes" without a reason is rejected (FR-27)
- [ ] `spikes/m3-common/evidence_schema.json` — a record with result "pass", kind "automated" and all required environment fields validates; result "not tested", kind "manual", detail over 200 characters, or an unknown backend are rejected (NFR-05, §5.2.1)
- [ ] `spikes/m3-common/atspi_readback.py` — against a stub app that prints steps and a fake Atspi layer, a matching run reports mismatches 0 and includes accent, grapheme and astral; one injected mismatch exits 1; an unreachable registry exits 69 after at most 10 s and never prints a pass (NFR-04, EC-20, EC-26)
- [ ] `spikes/publish-offline/tests/test_probe_manifest.py` — passes on the real manifests; mutated copies each fail: an extra or missing finish-arg, a different runtime version, a source without sha256, a Typst sha256 or URL differing from the Containerfile, `--share=network` present, CARGO_NET_OFFLINE not "true", "--frozen" missing, and a fixture containing "@preview" (FR-16, FR-22, NFR-02, NFR-03)
- [ ] `stesura-core` — no new unit test is added; the existing suite still reports at least 67 passed and 0 ignored, and no new test in any spike carries `#[ignore]` (NFR-06)

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

- [ ] `chapter-sheets --smoke` — realises the view on the fixture under Xvfb with GTK >= 4.22 and libadwaita >= 1.9, prints versions, exits 0; a build against gtk4 0.9 or a host below the floor exits 69 and is recorded as not tested (FR-01, EC-05)
- [ ] `chapter-sheets-spike.yml` — the pkg-config floor gate fails the job before any check when gtk4 < 4.22 or libadwaita < 1.9 (mutated runner image or lowered requirement in a dry run); all builds use `--locked`; Cargo.lock is committed; the job is path-filtered and has its own concurrency group (FR-01, NFR-02, EC-05, EC-28)
- [ ] `chapter-sheets --check scroll` — scripted scroll top, middle, bottom, top over the 100-chapter fixture: EvidenceRecord A-SCROLL result pass, max_misalignment_px <= 1.0, max_edge_jump_px <= 1.0 and every edge moves by the scroll delta ± 1 px between consecutive frames; the record conforms to the evidence schema (FR-02)
- [ ] `chapter-sheets --check scroll` — scrollbar drag to the end before lazy line validation (EC-06): every frame from the jump to idle is sampled; a frame whose edge differs from the validated position by more than 1 px makes the run exit 1 with max_edge_jump_px reported; a forced misaligned geometry (test hook that offsets the draw by 3 px) must produce exit 1 and result fail (FR-02, EC-06)
- [ ] `chapter-sheets --check resize` — window widths 1200, 800 and 500 px (the last below `page.width + 2 × 24`): at each width sheet edges are within 1 px of text extents, `page.pad-x` = 24 px at the narrow width, and no sheet edge pixel lies inside an ink row (FR-03, EC-31)
- [ ] `chapter-sheets --check zoom --zoom <pct>` — for each of 50, 75, 100, 125, 150, 200: misalignment <= 1 px against pixel_oracle; at a step that rewraps paragraphs the line-extent count changes and the edges match the new extents in the next frame (FR-04, EC-32)
- [ ] `chapter-sheets --check boundary-edits` — in-chapter typing at the last character, Enter at the end of a chapter, Backspace at the first character of a chapter, selection across two chapters then Delete, paste of text containing a newline across a boundary: after each, buffer text equals `Manuscript::project().text`, chapter count is 100, and the separator is intact (FR-05, EC-07)
- [ ] `chapter-sheets --check boundary-edits` — an edit the guard cannot express, and a core `replace` error: the default emission is stopped, the buffer is unchanged, the rejection counter increments, and the scenario fails only if a legal edit was rejected; the scenario-end equality check runs in every case (EC-07)
- [ ] `chapter-sheets --check boundary-edits` — run with `G_DEBUG=fatal-criticals`: nested per-chapter deletions do not re-enter with a held `RefCell` borrow and produce no GTK critical about invalidated iters (EC-22)
- [ ] `chapter-sheets --check empty-trailing` — caret placed in chapter 37 (empty) and in the trailing empty chapter, one letter typed in each: the sheet of each covers the new line, neighbours do not overlap, the desk below the last sheet is `page.desk` colour, misalignment <= 1 px (FR-06, EC-01, EC-02)
- [ ] `chapter-sheets --check large` — the 150,000-word, 100-chapter fixture loads, scroll and boundary scenarios pass, buffer equals projection, in the release profile (FR-07)
- [ ] `chapter-sheets --latency` — release build: xdotool types 500 characters into chapter 50, 3 runs (one starting immediately after a scrollbar jump per EC-23): p95 < 50 ms, cpu and nproc recorded, record labelled x11-xvfb; a debug build exits 64 and prints nothing (FR-07, NFR-01, EC-23)
- [ ] `chapter-sheets --check titles` — buffer text equals projection text with 0 title characters (scalar count equal); one Heading level-1 label per chapter exists, each positioned inside its chapter-head space; a title containing accents, «» and 🌱 renders and leaves buffer length unchanged (FR-08)
- [ ] `chapter-sheets --check titles` — fallback strategy T2: only attempted when overlays fail alignment or NFR-01; if used, the verdict row states there is no screen-reader path for titles (FR-08, FR-10, §4.3.4)
- [ ] `chapter-sheets --check ime-dead-key` — with GTK_IM_MODULE=gtk-im-context-simple, xdotool key dead_grave then e inside a chapter: preedit_seen true, committed_once true, text "è" present once; the same at the last position of a chapter: separator_kept true and chapter count unchanged; Xvfb result is labelled automated and is never recorded as IBus evidence (FR-09, EC-08)
- [ ] `chapter-sheets --a11y-probe` + `atspi_readback.py` — under dbus-run-session with at-spi-bus-launcher, text and caret read over AT-SPI equal the buffer at the sampled steps, title overlays report role heading and the title as name; record A-ORCA-ATSPI labelled "automated AT-SPI, Xvfb, no Orca" (FR-10)
- [ ] `chapter-sheets --a11y-probe` — no accessibility bus: exit 69, the verdict row for A-ORCA-ATSPI is "not tested", never pass, and A-ORCA-MANUAL carries the Orca path and reason (FR-10, EC-20, NFR-05)
- [ ] `chapter-sheets --manual` — owner session on GNOME 50: IBus preedit at a chapter boundary and Orca reading a chapter and a title; a manual row exists only if performed, with performer, date, GNOME version, backend, IM engine and Orca version; otherwise "not tested" with reason (FR-09, FR-10, NFR-05)
- [ ] `chapter-sheets-spike.yml` repeatability — every automated check step runs 3 times with the same seed: identical pass/fail results, and a flaky injected check fails the step; latency compared only on the p95 threshold result (NFR-07, EC-29)
- [ ] `chapter-sheets VERDICT.md` — `verdict_lint.py --experiment a --final` passes in the workflow; each of the 11 criteria IDs (A-BUILD to A-CANON) appears once; the three canon gaps (empty chapter, drop cap, pad-top versus head order) appear under A-CANON with a decision; an (a) FAIL outcome additionally requires the ADR and plan §8 line (FR-11, FR-12, FR-13)
- [ ] `publish-offline net-check` — inside the sandbox with --unshare=network: connect to 1.1.1.1:443 fails within 2000 ms, EvidenceRecord B-OFFLINE connected false, exit 0; run in a sandbox with network (control run) it exits 1 and every other (b) result is discarded as offline evidence (NFR-02, EC-16)
- [ ] `publish-offline export` — in the sandbox with network unshared, `chapter.typ` to `probe-out/manuscript.pdf`: exit 0; host `pdfinfo` reports Pages: 3 and page size 432 × 648 pt; `pdftotext` contains the Italian fixture sentence; EvidenceRecord reports typst_version and mode "process" (FR-14)
- [ ] `publish-offline export` — host `pdffonts` on the PDF: every row `emb` = yes and every font name belongs to the Typst-embedded set (Libertinus Serif, New Computer Modern, DejaVu Sans Mono); a mocked `pdffonts` row with emb = no makes the workflow step fail (FR-15)
- [ ] `publish-offline export --source font-request.typ` — a font installed in the runtime but not bundled is requested: the PDF's font list does not include it, Typst's unknown-font-family warning appears in the record's warnings, all listed fonts are embedded (FR-15, EC-12)
- [ ] `publish-offline export` failure modes in the sandbox — second export to the same destination exits 2 with the file sha256 unchanged; `--typst /app/bin/typst-missing` exits 3 and prints a message; `slow.typ` with --timeout-ms 500 exits 4, no destination and no .partial file; none of them prints a pass record (FR-14, FR-17, EC-09, EC-10, EC-11)
- [ ] `publish-offline spell` with spell-mixed.txt and the runtime `/usr/share/hunspell/it_IT` stem — exactly one B-SPELL line for the planted misspelling with offsets slicing back to it, summary words_checked > 0, flagged = 1; the workflow compares the flagged list with the expected list (FR-18)
- [ ] `publish-offline spell` with spell-correct.txt and personal-words.txt — flagged = 0 for accents and elisions ("l’età", "perché", «») and for the personal word, words_checked > 0; with the personal list removed the personal word is flagged (control) (FR-19)
- [ ] `publish-offline spell` error exits — dictionary stem absent exits 10, corrupted .aff exits 11, non-UTF-8 text exits 12; none exit 0, and a run reporting words_checked == 0 fails the workflow criterion (FR-18, EC-03, EC-13, EC-14)
- [ ] `publish-offline spell` dictionary source — attempt 1 reads the runtime path; if absent the attempt-1 fail is recorded with its path and only then attempt 2 (checksummed bundle) is used; a spellbook parse failure triggers one zspell attempt and, if it also fails, B-SPELL-FLAG is fail and OQ-14 is updated; in every case the path and licence are copied into the verdict (FR-20, FR-21, EC-13, EC-14)
- [ ] `publish-offline-spike.yml` Typst pin — flatpak-builder --download-only succeeds with the Containerfile URL and sha256; a copy of the manifest with a mutated sha256 fails the download and the workflow asserts that failure; no `curl` or other unchecksummed download step exists in any new workflow (FR-16, NFR-02, EC-15)
- [ ] `publish-offline-spike.yml` permissions — the probe manifest finish-args equal the production manifest as a set, `tests/test_flatpak.py` passes unchanged, `flatpak info --show-permissions` of the installed probe has no entry beyond production; the PDF is written under the app's own data directory with no added `--filesystem` (FR-22, NFR-03, EC-17)
- [ ] `publish-offline-spike.yml` repeatability and offline build — flatpak-builder runs offline after prepare.sh with vendored crates, `--frozen`, CARGO_NET_OFFLINE=true; export and spell steps run 3 times with identical results; Typst version is read inside the sandbox via `typst --version` (NFR-02, NFR-07, EC-29)
- [ ] `publish-offline VERDICT.md` — `verdict_lint.py --experiment b --final` passes; it names the Typst mode, the spellbook version taken from Cargo.lock, the dictionary path and licence, and states MC-02 as pass or fail in one sentence; aarch64 stated as untested (FR-21, OQ-10)
- [ ] `text-input-a11y --check preedit` — ScriptedImContext emits preedit-start, preedit-changed ("ni", cursor 1, underline attribute), then commit "ñ" then preedit-end: preedit drawn inline at the caret with attributes applied, model and accessible contents never contain "ni" while composing, committed_once true, text "ñ" appears once (FR-23)
- [ ] `text-input-a11y --check preedit` — cancel path: preedit-changed then preedit-end with no commit leaves the model unchanged and clears the display; commit before preedit-end inserts once and clears the preedit; preedit-changed with an empty string clears it; repeated identical preedit-changed is a no-op (FR-23, EC-27)
- [ ] `text-input-a11y --check surrounding` — retrieve-surrounding with accented, combining and astral text and caret in the middle: the call recorded by ScriptedImContext carries the model text, caret byte and anchor byte matching `TextModel::surrounding` in all samples (surrounding_matches == samples) (FR-24)
- [ ] `text-input-a11y --check surrounding` — delete-surrounding crossing the start, crossing the end and with negative n_chars: delete_clamped true, outside_text_unchanged true, no panic or GTK critical, and no change notification when nothing is deleted; a byte index inside a scalar is ignored and logged (FR-24, EC-04, EC-18, EC-19)
- [ ] `text-input-a11y --check dead-key` — real IMMulticontext with gtk-im-context-simple under Xvfb, xdotool dead_acute then e: preedit then commit "é" once; labelled automated real-IM-path, not IBus (FR-23)
- [ ] `text-input-a11y --a11y-probe` + `atspi_readback.py` — widget with role TextBox: text, caret and selection read over AT-SPI equal the model at >= 10 offsets including an accented letter, a combining sequence and an astral emoji; mismatches 0; counts are in characters, not bytes, and contents never include preedit (FR-25, NFR-04)
- [ ] `text-input-a11y --a11y-probe` — empty widget returns "" and caret 0; after each model change update_caret_position, update_contents and update_selection_bound notifications are observed by the client; no registry: exit 69 and the row is "not tested" (FR-25, EC-04, EC-20, EC-26)
- [ ] `text-input-a11y` bindings — if gtk4-rs 0.11 lacks AccessibleTextImpl or IMContextImpl subclassing, the build is not worked around with `unsafe`; the verdict outcome is ALTERNATIVE with an ADR (hidden GtkTextView proxy) needing owner approval, otherwise FAIL (FR-26, EC-21)
- [ ] `text-input-a11y --manual` — owner session: IBus composing engine and ibus-typing-booster (surrounding text), Orca reading text and caret on GNOME 50 Wayland; recorded only if performed, otherwise C-MANUAL "not tested" with path and reason; the verdict states which of preedit, surrounding text and accessible text were automated and which manual (FR-26, NFR-05)
- [ ] `text-input-a11y VERDICT.md` — `verdict_lint.py --experiment c --final` passes; MC-03 is stated pass, fail or alternative in one sentence (FR-26, FR-27)
- [ ] `stdout` contract of all spikes — every automated mode prints only EvidenceRecord JSON lines validating against the schema, exits 0 only after printing a record with result pass, exits 64 on unknown flag, and 69 is never turned into pass (§5.1.1, NFR-05)
- [ ] `M3 branch diff guard` — `git diff main...HEAD --name-only` has 0 paths under `src/` or `crates/stesura-core/`; no `Workspace`, `build_window` or `ui::smoke` change; the only root change is the `exclude` list; no spike crate appears as a dependency of the app or core (FR-28, AD-07)
- [ ] `application.yml` on the exact M3 SHA — runs because root Cargo.toml changed: core tests >= 67 passed, ignored == 0; `stesura-core` builds with `--no-default-features` and for aarch64-linux-android with 0 new dependencies; clippy and fmt are green; `flatpak.yml` and `tests/test_flatpak.py` unchanged and passing (NFR-03, NFR-06)
- [ ] `Cargo.lock` of the root workspace — unchanged by the M3 branch (the exclude edit adds no member or dependency), asserted by `git diff --exit-code Cargo.lock` with `--locked` builds (NFR-02, NFR-06)
- [ ] `ADR and plan section 8` — on an (a) FAIL or (c) ALTERNATIVE: `docs/decisions/ADR-15-*.md` exists with Context, Decision, Consequences and Status, is linked from DEVELOPMENT.md, and the plan §8 file has a line in the `YYYY-MM-DD — SP … — … — …` format; on PASS both are absent and the verdict says so (FR-13, FR-26)
- [ ] `DEVELOPMENT.md` M3 checkpoint — lists the three outcomes, exact-SHA run links of completed runs only (no cancelled, skipped or pending run cited) and the 2026-12-07 evidence only as history (FR-27, FR-29, EC-28, EC-30)

### 7.3 Acceptance tests

<!-- OWNER: sp-pm (initial draft), sp-qa (enrichment). -->

<!-- Canon present: `docs/canon/ui-design-bible.md`. Rows for FR-02 to FR-11 assert canon vocabulary. Experiments are not production surfaces, so canon rows assert the shape of the sheet (§6.4) and record gaps; they do not gate visual polish. -->

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | M1 merged and the spike manifest pinned to gtk4 0.11 / libadwaita 0.9 | the spike is built with `cargo +stable build --locked` on the GNOME 50 image | the build succeeds and `Cargo.lock` is committed; the spike is absent from the workspace members | Root `Cargo.toml` `exclude` list |
| FR-01 | a spike manifest that differs from the floor versions | the build is run | the check fails and names the mismatched crate |  |
| FR-02 | the 100-chapter fixture loaded in the sheet editor | the view is scrolled to top, middle, bottom and back with the scripted scroll | every sheet edge is within 1 px of its first and last line extents and no edge jumps between frames |  |
| FR-02 | lazily validated lines far below the viewport | a scrollbar drag jumps to the end | edges are correct once the lines are validated, or the failure is recorded in the verdict |  |
| FR-03 | the fixture open at 3 window widths | the window is resized between them | sheet width and edges follow the text; misalignment is at most 1 px |  |
| FR-03 | a width narrower than the sheet | the window is resized | the sheet narrows or scrolls as the verdict records; no edge is drawn through text |  |
| FR-04 | the fixture open | each offered zoom step is applied | sheet edges and chapter-head space scale with the text; misalignment is at most 1 px |  |
| FR-04 | a zoom step that changes line wrapping | zoom is applied | edges are recomputed and match the new line extents |  |
| FR-05 | the caret at the last character of a chapter | a character is typed, then deleted, then Enter is pressed | the sheet edge moves with the text and the chapter count is unchanged |  |
| FR-05 | a selection spanning two chapters | Delete is pressed | the virtual chapter separator is not removed by a core projection check, or the divergence is recorded as a fail in the verdict |  |
| FR-06 | an empty chapter between two non-empty chapters | the editor draws the view | the empty chapter shows a sheet with its chapter-head space, with no collapsed or overlapping edge |  |
| FR-06 | a trailing chapter that is empty | the caret is placed in it and a letter is typed | the sheet extends to cover the new line |  |
| FR-07 | the 150,000-word, 100-chapter fixture in a release build | the keystroke latency script runs | p95 input-to-render is below 50 ms and edges stay aligned; hardware is recorded |  |
| FR-07 | the same fixture in a debug build | the latency script runs | the result is labelled debug and is not compared with release timings |  |
| FR-08 | the fixture with chapter titles | the buffer text is read back | it equals the manuscript projection text with 0 title characters, offsets counted in Unicode scalar values |  |
| FR-08 | a title containing accents, «» and 🌱 | the title is drawn | it renders in the chapter-head space and the buffer text length is unchanged |  |
| FR-09 | a real session with a real input method (manual) and a scripted IM context (automated) | preedit text is composed at the caret in a chapter | the preedit shows inline at the caret, commit inserts the text once, and the result is labelled manual or automated accordingly |  |
| FR-09 | a preedit in progress at a chapter boundary | commit is applied | no chapter separator is removed and the result is recorded; Xvfb alone is not counted as evidence |  |
| FR-10 | the accessibility bus available in a real session | the editor text and caret are read through AT-SPI | the chapter text and caret offset match the buffer and the Orca path is written in the verdict |  |
| FR-10 | no accessibility bus (CI under Xvfb) | the check runs | the criterion is marked not tested for Orca, not pass |  |
| FR-11 | a drop cap, sheet geometry in the scroller or hyphenation that GtkTextView cannot render | the shortfall is found | it is logged as a canon gap against `ui-design-bible.md` §6.4 and §4.3 with a decision; the sheet follows the bible anatomy (desk, sheet, chapter head, paragraphs) and the `page.sheet` token where achievable |  |
| FR-12 | the experiment finished | the verdict is read | every parent §6.1 phase-3(a) criterion has a pass, fail or not-tested row with a label (scroll, resize, zoom, boundary edits, empty and trailing chapter, 150,000-word fixture, titles outside the buffer, IME preedit, Orca path) |  |
| FR-12 | a criterion that was not run | the verdict is read | it is marked not tested and not omitted |  |
| FR-13 | at least one criterion failed | the milestone is closed | an ADR in `docs/decisions/` records the custom-widget fallback and plan §8 has a matching entry |  |
| FR-13 | all criteria passed | the milestone is closed | no fallback ADR is required and the verdict says so |  |
| FR-14 | the Flatpak sandbox started with network unshared | the export smoke runs on the fixture chapter | a PDF is produced with the expected page count and extractable text |  |
| FR-14 | the sandbox with a missing Typst binary | the smoke runs | it fails with a non-zero exit and an error message, never a silent pass |  |
| FR-15 | the exported PDF | `pdffonts` is run on it | every listed font shows `emb = yes` |  |
| FR-15 | a fixture using a font that is not bundled | the export is run | the export fails or the font is reported as not embedded; system fonts are ignored |  |
| FR-16 | the workflow and manifest | they are inspected | Typst is fetched by URL and sha256 and invoked with system fonts disabled |  |
| FR-16 | a wrong checksum | the build is run | the build fails |  |
| FR-17 | an export that is cancelled or times out | the export ends | a typed error is returned and no partial file remains |  |
| FR-17 | a destination file that already exists | the export is requested | the existing file is untouched and the export is refused |  |
| FR-18 | a text with one misspelled Italian word | the checker is run in the sandbox without network | that word is flagged and nothing else is |  |
| FR-18 | the dictionary missing from the sandbox | the smoke runs | it fails, never reports zero misspellings as a pass |  |
| FR-19 | a text of correct Italian words with accents and elisions (for example "l’età", "perché") | the checker is run | 0 words are flagged |  |
| FR-19 | a personal word added to the personal list | the checker is run | the word is not flagged |  |
| FR-20 | the checker in the sandbox | its dictionary path is inspected | the dictionary comes from the runtime or the bundle, not a download, and licences are listed in the verdict |  |
| FR-20 | a dictionary with an unknown licence | the verdict is written | it is flagged for the separate R-10 licence review |  |
| FR-21 | MC-02 evidence | the verdict is read | it names the Typst mode, the checker crate and version, and states pass or fail for MC-02 in one sentence |  |
| FR-21 | Typst as a process proves unsuitable | the verdict is read | the alternative mode is named and OQ-14 is updated |  |
| FR-22 | the manifest before and after the experiment | the `finish-args` are compared | they are identical and `tests/test_flatpak.py` passes |  |
| FR-22 | an experiment that needs a new permission | the verdict is written | it is recorded as a fail or an explicit exception, not a silent widening |  |
| FR-23 | a custom-widget experiment on the GNOME 50 floor with a scripted IM context | preedit-changed is emitted | the preedit string, cursor and attributes are drawn inline at the caret |  |
| FR-23 | a preedit that is cancelled | preedit-end is emitted without commit | the preedit disappears and the buffer is unchanged |  |
| FR-24 | text around the caret | the input method asks for surrounding text | the widget returns the text and caret offset that match the model, including accented and astral characters |  |
| FR-24 | a delete-surrounding request that crosses the start of the text | it is applied | the widget clamps or rejects it without a panic and without altering text outside the range |  |
| FR-25 | the widget and an AT-SPI client in a real session | text, caret and selection are read | they equal the model; the sampled offsets give 0 mismatches (NFR-04) |  |
| FR-25 | an empty widget | the client reads text and caret | an empty string and offset 0 are returned |  |
| FR-26 | preedit, surrounding text and accessible text demonstrated | the verdict is read | each part is marked automated or manual with versions and backend, and MC-03 is stated as pass |  |
| FR-26 | one of the three cannot be demonstrated on the floor | the milestone is closed | an ADR with the alternative is approved by the owner, otherwise MC-03 is fail |  |
| FR-27 | any verdict | it is read | it is dated and gives GTK, libadwaita, Typst and checker versions, backend, build profile, the time box and the stop rule |  |
| FR-27 | an experiment that hit its stop rule | the verdict is written | it records the result reached so far and the reason for stopping |  |
| FR-28 | the diff of the M3 branch | it is inspected | 0 files change under `src/` or `crates/stesura-core/`, and `Workspace`, `build_window` and `ui::smoke` are untouched |  |
| FR-28 | spike code that imports a production module | it is reviewed | it is rejected as promotion of experiment code |  |
| FR-29 | the M3 verdict | it is read | 2026-12-07 results appear only as history and no criterion cites them as evidence |  |
| FR-02 | the 100-chapter fixture displayed | a sheet is rendered | the desk, sheet, chapter head and paragraphs follow canon `ui-design-bible.md` §6.4 Manuscript page anatomy using tokens `page.desk`, `page.sheet`, `page.sheet-edge`, `page.ink`, state Default, Paper profile (§4.1) |  |
| FR-03 | a window narrower than `page.width` + 2 × 24 px | the view is displayed | page geometry renders per canon §4.4 with `page.pad-x` reduced to 24 px |  |
| FR-04 | each zoom step 50 to 200 % | the view is displayed | `page.width`, `page.pad-x` and `type.body.size` scale per canon §4.4 and §4.3 with no hard-coded colour outside the tokens |  |
| FR-06 | an empty chapter | the view is displayed | the sheet renders per canon §6.4 where defined; the empty-chapter state is recorded as a CANON GAP with an owner decision, not invented |  |
| FR-08 | a chapter with a title | the chapter head is drawn | the head renders per canon §4.3 `type.chapter-head` (4 em above, title, 2 em below) and the order against `page.pad-top` is recorded as a CANON GAP |  |
| FR-11 | the canon bible present | each of the three canon gaps (empty chapter, `type.dropcap.lines` on GtkTextView, `page.pad-top` versus chapter head order) is found | each appears as a `CANON GAP` row in A-CANON with a decision, and no canon anchor is invented |  |
| FR-10 | the title overlays | read over AT-SPI | each exposes role heading level 1 and the title as name per canon §8 accessibility |  |
| FR-23 | the preedit drawn inline | the screen is inspected | the caret and focus indicator follow canon §8 accessibility; any visual shortfall is recorded as a CANON GAP, not gated (experiment is not a production surface) |  |
| FR-05 | a paste of text containing a newline that spans a chapter boundary | the paste is applied | the buffer equals the core projection and chapter count is unchanged, or the divergence is recorded as a fail |  |
| FR-07 | the fixture and the latency run starting immediately after a scrollbar jump | typing starts during lazy line validation | samples count toward p95 and edges are re-measured after validation |  |
| FR-09 | no composing input method available (CI) | the check runs | only the `gtk-im-context-simple` dead-key path is labelled automated and IBus is marked manual or not tested |  |
| FR-12 | any row marked pass | the verdict is linted | `verdict_lint.py --final` rejects a pass whose Evidence is neither a completed CI run on the exact SHA nor a manual entry with performer and session |  |
| FR-13 | an outcome FAIL with the ADR missing or the plan §8 line missing | the milestone is closed | closing is refused and the missing artefact is named |  |
| FR-14 | the sandbox with network access (control run) | net-check runs | it exits 1 and no export result counts as offline evidence |  |
| FR-16 | the Typst archive sha256 mutated in a manifest copy | flatpak-builder download-only runs | the download fails and the workflow records that failure as the expected result |  |
| FR-18 | a dictionary that loads but a text with 0 words | the spell check runs | words_checked is 0 and the criterion is fail, not pass |  |
| FR-21 | spellbook cannot parse it_IT.aff | the fallback is tried | zspell is attempted once and the verdict names the crate actually used and its version |  |
| FR-24 | an input method asks for surrounding text on an empty widget | retrieve-surrounding is emitted | the text is empty and caret and anchor bytes are 0 |  |
| FR-25 | text containing "e" + U+0301 and an astral emoji | the AT-SPI client reads caret positions | offsets are in characters and match the model with 0 mismatches over >= 10 samples |  |
| FR-26 | the verdict for experiment (c) | it is read | each of preedit, surrounding text and accessible text states automated or manual and the Orca and IBus parts are not claimed from Xvfb or from a scripted context |  |
| FR-27 | a stop rule hit in (a) after S1 and S2 | the verdict is written | outcome FAIL, "Stop rule hit: yes" with the reason, and the ADR and plan §8 line (FR-13) |  |
| FR-28 | spike (a) depending read-only on `stesura-core` by path [ASSUMED reading, OQ-17] | the diff is reviewed | it is accepted; it is rejected only if production code imports spike code, or spike code is copied into `src/` or `crates/` |  |
| FR-28 | `Cargo.toml` root | the diff is inspected | only the `exclude` list changed and `Cargo.lock` is unchanged |  |
| FR-29 | a verdict row citing `RESULTS.md` of 2026-12-07 as Evidence | the verdict is linted | the lint fails with the row named |  |

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

- [ ] **OQ-01** — [ASSUMED] FR and NFR IDs are local to M3 and each FR names its parent FR (FR-15, FR-26, FR-28, FR-29). The parent IDs are not reused.
- [ ] **OQ-02** — [ASSUMED] "Aligned" means at most 1 logical pixel between a sheet edge and the first or last line extent of its chapter. The parent gives no tolerance.
- [ ] **OQ-03** — [ASSUMED] The latency target for experiment (a) is the parent's assumed NFR-01: p95 below 50 ms, release build, on the 150,000-word, 100-chapter fixture.
- [ ] **OQ-04** — [ASSUMED] Each experiment has a time box and stop rule set by the sp-architect or plan before it starts and recorded in its verdict. The request names none and D-10 forbids dates, so no number of days is fixed here.
- [ ] **OQ-05** — [ASSUMED] Experiment (a) lives in a new spike `spikes/chapter-sheets/`, outside the workspace, with its own path-filtered workflow. The assessment found this the least invasive place. Architect decision.
- [ ] **OQ-06** — [ASSUMED] Experiment (b) must run inside the Flatpak, but `spikes/` is excluded from that build (assessment C1). The code is assumed to be a new workspace member or a manifest change, decided by the architect. A pass that needs wider permissions is a fail or a recorded exception (FR-22).
- [ ] **OQ-07** — [ASSUMED] Following parent OQ-14, the spell checker is a Rust Hunspell-compatible crate and Typst runs as a controlled, cancellable process, unless the experiment shows otherwise. Typst has no spell check. The crate and the mode are chosen by the architect and recorded in the verdict (FR-21).
- [ ] **OQ-08** — [ASSUMED] Experiment (c) builds a new widget module on the GNOME 50 floor, not an extension of `surface.rs`. Preedit and AT-SPI readback are manual in a real session; CI under Xvfb covers only a scripted IM context and is labelled so. A domain specialist for GTK accessibility and input methods is needed (assessment handoff).
- [ ] **OQ-09** — [ASSUMED] The ADR location is `docs/decisions/`, which does not exist yet; the first ADR creates it. The "plan §8 entry" means a row in `docs/plans/lp-20261217-stesura-1-0-plan.md` §8 Plan Changes.
- [ ] **OQ-10** — [ASSUMED] Typst availability is x86_64 only; aarch64 is stated as untested and not a pass criterion.
- [ ] **OQ-11** — Blocking decisions for the architect from the assessment: C1 (where sandbox-run experiment code lives), C2 (Typst integration mode), C3 (checker crate). Not product questions, but they must be settled before experiment (b) starts.
- [ ] **OQ-12** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] The production sheet editor, Enter gestures, formatting and failure UX (M6, FR-12 to FR-21 of the parent).
- [ ] **OQ-13** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Production spelling UI, personal word storage and no-underline-until-asked behaviour (phase 9), and the full dictionary licence audit (R-10, separate review).
- [ ] **OQ-14** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] The production paginated page widget (phase 10) and production preview and PDF export (phase 11, parent FR-27, FR-28 and FR-29 full scope).
- [ ] **OQ-15** — Vision alignment: no conflict with B1, P3, P5 or NG1 to NG7 (section 1.5). No blocking flag.
- [ ] **OQ-16** — Assessment reference: `docs/specs/sp-20261220-m3-risk-experiments-assessment/consolidated-inputs.md` (Spec Inputs). Its static-reading statements marked [I] stay unverified until the experiments run them.
- [ ] **OQ-17** — [ASSUMED] FR-28 acceptance row "spike code that imports a production module is rejected" versus AD-07 (experiment (a) depends read-only on `stesura-core`): the rule is read as forbidding production code that depends on spikes, or spike code copied into production; a read-only path dependency of a spike on `stesura-core` is allowed. The original PM row is kept and a clarifying row is added in §7.3; the owner must confirm. Testable meanwhile through the diff guard in §7.2.
- [ ] **OQ-18** — `docs/canon/spec/` does not exist, so §6.2 (Spec Impact) and §6.3 are omitted and no test targets them.
- [ ] **OQ-19** — [CANON-GAP] Three UI canon gaps from §6.1 are open: (1) no state for an empty chapter in §6.4 (EC-01); (2) `type.dropcap.lines` (3 lines) cannot be laid out by GtkTextView; (3) order of `page.pad-top` versus `type.chapter-head` space is unspecified. Acceptance rows in §7.3 record them as CANON GAP and test only that they are logged under A-CANON with a decision; no canon anchor was invented.
- [ ] **OQ-20** — [ASSUMED] Unverified assumptions that tests depend on: (1) the GNOME 50 runtime provides `/usr/share/hunspell/it_IT.{aff,dic}` (otherwise attempt 2 of §4.3.4, bundled dictionary); (2) gtk4-rs 0.11 supports `AccessibleTextImpl` and `IMContextImpl` subclassing without `unsafe` (otherwise the §7.2 bindings test yields ALTERNATIVE or FAIL); (3) the `spellbook` crate version that parses `it_IT.aff` (taken from Cargo.lock; zspell is the fallback). Tests assert the fallback behaviour, not these assumptions.
- [ ] **OQ-21** — Testability note, not blocking: Orca, real IBus preedit and Wayland behaviour cannot be automated in CI (Xvfb, no Orca). Tests label them manual or not tested, and the verdict lint allows "not tested" only for A-ORCA-MANUAL, A-IME-MANUAL and C-MANUAL with path and reason. Latency (A-LARGE-LATENCY) depends on runner hardware; only the p95 threshold result is asserted to repeat.
