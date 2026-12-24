# [LP-PLAN] Stesura: from the current code to 1.0

```yaml
# metadata
project: stesura
version: 1.0.0
supersedes: null
context-priority: high
```

**Date**: 2026-12-17
**Author**: lp-planner
**Status**: draft
**Spec ref**: `docs/specs/lp-20261217-stesura-1-0-spec.md`

---

## 1. Context

The domain layer is a sound but narrow base and the live GTK editor cannot edit a multi-chapter book (spec §1). This plan orders the spec's sixteen phases into milestones by dependency and risk, with no dates (D-10): foundations and risk experiments first, then the content model and editing session, then the continuous editor up to owner check 1, then the first-test tools (notes, outline, spelling, page views, PDF) up to owner check 2 and the first user-test candidate. Phases 13 to 16 are outline milestones, re-specified after the first user test (D-01). Each milestone maps to exactly one spec phase and inherits its §6.1 gate; the SP that implements it owns the detailed verification.

---

## 2. Key Decisions

| Decision | Rationale | Implication |
|----------|-----------|-------------|
| One milestone per spec phase, sixteen milestones, no subdivision | Spec §6 already slices work by dependency; the §6.1 gates are the acceptance criteria | SP-specs are generated per milestone; a phase that proves too broad is raised in §8, not split here |
| Wave 1 = Milestones 1, 2, 3 (tech debt and foundations first) | Assessment "Tech debt first": crate split with CI and container fixes, duplicate histories removed, typed errors, owned library handle, `ui.rs` split, keyboard smoke and audit | No feature work before M1 closes; M2, M3 and M4 may run in parallel once M1 closes |
| The three risk experiments (M3) precede any editor or page work | R-05, R-06, R-09, R-10 are the rework risks; written pass/fail decisions are cheaper than late discovery | M6 and M10 briefs carry the recorded experiment verdicts; a 3a fail switches M6 to the custom-widget fallback via §8 |
| Content model and offset semantics freeze (M4) before the editing session (M5) and the editor (M6) | R-04, R-13: plain strings now would rework offsets, history and journal later | The on-disk format changes without migration (D-08); OQ-19 approval is a gate of M4 |
| Release-profile bundle and install steps are part of M6, before owner check 1 | R-14: a debug bundle distorts the hands-on checks | Flatpak manifest and `test_flatpak.py` change inside M6 |
| M7 to M11 are five independent small milestones after owner check 1 | R-20: author feedback must arrive early; the phases share only M6 as input (M8 also needs M7) | They can be executed in any dependency-respecting order; M12 waits for all five and owner check 2 |
| Owner checks are milestone gates, not separate milestones | D-09: short hands-on sessions on real GNOME after the continuous editor and after the page views | M6 and M10 cannot close without the recorded check |
| Milestones 13 to 16 are outline only | D-01: no detailed design after the first user test | A new LP-spec revision re-specifies them after M12; their briefs here are placeholders |

---

## 3. Constraints

| Constraint | Source | Value |
|------------|--------|-------|
| Deadline | D-10 | none; no dates, estimates or velocity targets; effort sizes below are relative, not durations |
| Stack | spec §5.1 | Rust (pinned toolchain, committed `Cargo.lock`), GTK 4 / Libadwaita at the GNOME 50 runtime floor (OQ-12), Cargo workspace core + application, Typst for preview/PDF, no WebView |
| Data safety | spec §5.3 | No operation reaches the UI before its interruption, conflict and Undo behaviour is tested |
| Workspace changes | spec §5.3 | CI path filters, `--workspace` commands, container seed/bootstrap/smoke detection, contract tests and command docs change in the same pull request |
| Gates | spec §6.1, `AGENTS.md` §5 | Every milestone passes the §5 gates on the exact candidate commit; skipped or cancelled workflows are not passes; manual GNOME/Orca/Wayland checks are recorded only when performed |
| Canon | spec §5.1 | UI work complies with `docs/canon/ui-design-bible.md`; deviations are `CANON GAP` flags with a logged decision (OQ-18) |
| Branch policy | spec §5.3 | Short-lived branches, draft PRs into main; merge, release and Flathub publication need owner authorization |
| Scope before the first test | spec §2 Non-Goals 3 to 5 | Nothing beyond the `docs/IMPLEMENTATION.md` candidate bar; Italian and English only; basic PDF only; no import |

---

## 4. Criticalities & Dependencies

### Critical path

- **CP-01** — Milestone 1 (core crate with intact CI and container): every other milestone depends on it; a silent CI narrowing here (R-07) invalidates all later gates.
- **CP-02** — Milestones 4 → 5 (content model freeze, then GTK-free session with grouping and off-thread flush): the longest chain into the editor; M6 cannot start without both.
- **CP-03** — Milestone 6 and owner check 1: the fan-out point for M7 to M11; a fallback to a custom widget (R-05) lengthens this item by pulling IME and accessibility work forward.
- **CP-04** — Milestone 10 and owner check 2: the longest chain after check 1 (new paginated widget with IME and Orca) and the last gate before M12.

### External dependencies

| Dependency | Owner | Required by | Status |
|------------|-------|-------------|--------|
| GNOME 50 runtime, SDK and matching native CI/container libraries (OQ-12) | owner / project | M1 | pending |
| Owner approval of the on-disk format and sidecar layout ADR (OQ-19) | owner | M4 close | approved 2026-12-22 (revised ADR-15) |
| Typst pinned, checksummed source or binary vendorable offline (R-09) | project | M3 (b), M11 | pending |
| Italian and English dictionaries with audited licences (R-10, NFR-08) | project | M3 (b), M9, M12 | pending |
| Real GNOME Wayland machine with Orca for owner checks (D-09) | owner | M6, M10 | pending |
| Branch protection readable and configured (R-18, CI-07) | owner | M12 (recorded), M16 (resolved) | pending |

### Open spec questions affecting sequencing

| OQ | Planning assumption |
|----|---------------------|
| OQ-12 | M1 raises the GTK/Libadwaita floor to the GNOME 50 runtime in CI and the container; if the owner rejects this, M3 (c) decides the accessible-text alternative by ADR and M10 absorbs the cost. |
| OQ-19 | M4 freezes the Markdown dialect and sidecar layout; its approval is MC-03 of M4. M5 does not start before it. |
| OQ-09 / OQ-17 | Cards (M8) and Page views (M10) are real modules, off by default; the paginated widget shares session state per ADR-03, and a new ADR is raised inside M10 if a shared buffer proves unsuitable. |
| OQ-14 | Spelling uses a Rust Hunspell-compatible checker and Typst runs as a controlled process; M3 (b) confirms or overturns this before M9 and M11 are briefed. |
| OQ-06 / OQ-07 / OQ-08 | The first test requires STO-01 to STO-05 and STO-10, NOT-01/02/04/05 and EDT-01/03; snapshots, backups, Find and Replace and footnotes are in M13. |
| OQ-16 | The owner is the first user tester; M12 has no external tester logistics. |

### Active risks

| Spec Risk ID | Mitigation in plan |
|--------------|--------------------|
| R-01 | Boundary rules tested GTK-free in M5 (MC-01); input-path smokes are MC-01 of M6; owner check 1 covers cross-chapter selection. |
| R-02, R-03 | History/flush split and grouping policy are M5 deliverables with measured latency (MC-02, MC-03); NFR-01 re-measured in M6 on the release profile. |
| R-04, R-13 | M4 precedes M5 and M6 on the critical path; the journal is generalised in M4 before the first sidecar (M7). |
| R-05, R-16 | Experiment 3a in M3 with explicit pass/fail; a fail is logged in §8 and M6's brief switches to the custom-widget fallback, pulling M3 (c) results forward. |
| R-06 | Experiment 3c in M3; M10 rewrites the widget in modules, reusing only the spike layout core. |
| R-07, R-08 | M1 MC-01/MC-02: same-PR CI, container and test updates; logged core test count; core-only change triggers CI. |
| R-09, R-10 | Experiment 3b in M3 with checksummed sources; sandbox export and spelling smokes; licence inventory closed in M12. |
| R-11, R-12 | Conflict resolution keeping both versions is M4 MC-02; reopen/reconcile path that keeps in-memory prose is M5 MC-02 and the save-failure smoke is M6 MC-02. |
| R-14 | Release-profile bundle and install steps inside M6, before owner check 1. |
| R-15 | Shared typography values in M10; observed in owner check 2. |
| R-17 | M2 adds the core-alone and no-feature builds; M8 and M10 each add the feature-alone and feature-omitted builds. |
| R-18 | Keyboard smoke and audit in M2; branch-protection limit recorded in M12 and resolved in M16. |
| R-19 | File access stays behind the core interface (M1, M4); portal validation is the first item of M13. |
| R-20 | Owner checks gate M6 and M10; M7 to M11 are small, independent milestones. |

---

## 5. Roadmap

The axis is ordinal (D-10): each bar is one sequence step, not a duration. Arrows in spec §6 are the authoritative dependency graph.

```mermaid
gantt
    title Execution Roadmap (ordinal sequence, no dates)
    dateFormat YYYY-MM-DD
    axisFormat %j
    section Wave 1 Foundations
    M1 Core crate                 :m1, 2000-01-01, 1d
    M2 Catalogs, registry, UI split :m2, after m1, 1d
    M3 Risk experiments           :m3, after m1, 1d
    section Model and session
    M4 Document model and storage :m4, after m1, 1d
    M5 Editing session            :m5, after m4, 1d
    section Continuous editor
    M6 Continuous editor and shell :m6, after m2 m3 m5, 1d
    Owner check 1                 :milestone, c1, after m6, 0d
    section First-test tools
    M7 Notes and Darlings         :m7, after c1, 1d
    M8 Outline and Cards          :m8, after m7, 1d
    M9 Italian spelling           :m9, after c1, 1d
    M10 Page views                :m10, after c1, 1d
    Owner check 2                 :milestone, c2, after m10, 0d
    M11 PDF preview and export    :m11, after c1, 1d
    M12 First user-test candidate :m12, after m8 m9 m11 c2, 1d
    section After the first test (outline)
    M13 Core completion           :m13, after m12, 1d
    M14 Feature modules           :m14, after m13, 1d
    M15 Import, export, languages :m15, after m13, 1d
    M16 Release 1.0               :m16, after m14 m15, 1d
```

---

## 6. Milestones

Target dates are "none (D-10)"; ordering is by the dependencies above. Effort is relative size only.

### Milestone 1 — Core crate with intact gates

**Target date**: none (D-10); first milestone, no predecessor
**Status**: [x] completed
**Effort**: M
**Spec phase**: Phase 1
**FRs in scope**: FR-01, FR-02

**Description**: The GTK-free core (domain, storage, session) lives in its own workspace crate with typed errors, an owned library handle, the duplicate histories removed, and CI, container and tests updated in the same pull request.

**Phase transition criteria** (all must be true to start the next milestone):
- [ ] MC-01 — Application, Flatpak and container workflows are green on the candidate commit, the logged core test count is not lower than before the split, and the existing smoke behaviour is unchanged.
- [ ] MC-02 — A core-only change triggers the application workflow, all commands run with `--workspace`, and the core compiles for `aarch64-linux-android` in CI.
- [ ] MC-03 — Core failures are typed values (no raw `io::Error` text reaches the UI), `EditingSession` owns or shares its library handle, unused `TextHistory` and `StructuralHistory` are removed, and the GTK floor decision (OQ-12) is recorded.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 1
frs: [FR-01, FR-02]
nfrs: [NFR-07, NFR-09]
risks: [R-07, R-08, R-19]
constraints: all from spec §5 + plan §3
input_from_previous: null
assessment_inputs: "assessment §Spec Inputs 'Tech debt first' and build-packaging-ci §Crate split"
```

---

### Milestone 2 — Translatable, modular shell

**Target date**: none (D-10); after M1, parallel with M3 and M4
**Status**: [x] completed
**Effort**: L
**Spec phase**: Phase 2
**FRs in scope**: FR-03, FR-04, FR-05, FR-30

**Description**: Gettext catalogs replace inline string pairs, a core feature and action registry persists state in `library.toml`, `ui.rs` is split by responsibility with unchanged behaviour, and keyboard smoke plus dependency audit run in CI.

**Phase transition criteria**:
- [ ] MC-01 — No hardcoded user-visible string remains; `.mo` catalogs for Italian and English are installed in the sandbox; an Italian-locale smoke passes.
- [ ] MC-02 — Feature state persists in `library.toml`; a build with no optional feature compiles and tests; `ui.rs` is split by responsibility with the smoke behaviour unchanged.
- [ ] MC-03 — A real GTK keyboard smoke and a dependency audit run in the application workflow.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 2
frs: [FR-03, FR-04, FR-05, FR-30]
nfrs: [NFR-06, NFR-07, NFR-08]
risks: [R-17, R-18]
constraints: all from spec §5 + plan §3
input_from_previous: "Milestone 1 deliverables: workspace layout, typed core errors"
```

---

### Milestone 3 — Risk experiments decided

**Target date**: none (D-10); after M1, parallel with M2 and M4
**Status**: [x] completed
**Effort**: M
**Spec phase**: Phase 3
**FRs in scope**: FR-15, FR-26, FR-28, FR-29 (feasibility only)

**Description**: Three time-bounded experiments produce written pass/fail decisions: (a) chapter sheets on `GtkTextView`, (b) Typst and Italian spell check inside the offline Flatpak, (c) IME and accessible text for a custom widget.

**Phase transition criteria**:
- [ ] MC-01 — Experiment (a) has a written verdict against every spec §6.1 criterion (scroll, resize, zoom, boundary edits, empty and trailing chapter, 150,000-word fixture, titles outside the buffer, IME preedit, Orca path); on fail, the custom-widget fallback is recorded as an ADR and logged in §8.
- [ ] MC-02 — Experiment (b): a sandbox smoke exports a PDF with embedded fonts and flags a misspelled Italian word offline; the Typst integration mode and spelling checker are recorded (OQ-14).
- [ ] MC-03 — Experiment (c): preedit, surrounding text and accessible text are demonstrated on the chosen GTK floor, or an alternative is approved by ADR.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 3
frs: [FR-15, FR-26, FR-28, FR-29]
nfrs: [NFR-04, NFR-08, NFR-09]
risks: [R-05, R-06, R-09, R-10, R-16]
constraints: all from spec §5 + plan §3; experiments are not production code (spec §9 "Spike")
input_from_previous: "Milestone 1 deliverables: workspace, GTK floor decision"
assessment_inputs: "assessment gtk-ui 'Sheets per chapter on GtkTextView', pagination-spike findings, build-packaging-ci 'PDF export' and 'Spellcheck'"
```

---

### Milestone 4 — Versioned format with lossless round-trip

**Target date**: none (D-10); after M1, parallel with M2 and M3
**Status**: [x] completed
**Effort**: L
**Spec phase**: Phase 4
**FRs in scope**: FR-06, FR-07, FR-08, FR-09, FR-10

**Description**: The typed document model and on-disk format are frozen, the journal is generalised to any sidecar, recovery conflicts keep both versions, and one damaged book no longer hides the library.

**Phase transition criteria**:
- [ ] MC-01 — Property and golden round-trip tests pass for every modelled element; unsupported content is preserved byte for byte or refused with an explicit message.
- [ ] MC-02 — Fault injection at every journal step, and conflict and damaged-book tests, leave the library listable and the book openable with both versions kept.
- [ ] MC-03 — The format and sidecar layout are recorded in an ADR approved by the owner (OQ-19).

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 4
frs: [FR-06, FR-07, FR-08, FR-09, FR-10]
nfrs: [NFR-03, NFR-07]
risks: [R-04, R-11, R-13, R-19]
constraints: all from spec §5 + plan §3; no migration of existing data (D-08)
input_from_previous: "Milestone 1 deliverables: core crate, typed errors"
assessment_inputs: "assessment storage §Findings critical 1, 3, important 4, 7"
```

---

### Milestone 5 — GTK-free editing session ready for views

**Target date**: none (D-10); after M4
**Status**: [x] completed
**Effort**: M
**Spec phase**: Phase 5
**FRs in scope**: FR-11, FR-13

**Description**: History is separated from persistence with grouping, off-thread debounced flush, composite text and structure actions, a change report for views and defined chapter-boundary rules.

**Phase transition criteria**:
- [ ] MC-01 — GTK-free tests cover the grouping policy (OQ-03), 50 or more grouped actions, Undo and Redo returning caret and affected place, composite text and structure actions, and every chapter-boundary key case (OQ-01, OQ-02).
- [ ] MC-02 — Flush runs off the recording path without blocking history; a storage failure keeps the in-memory prose and offers a reopen and reconcile path instead of poisoning the session.
- [ ] MC-03 — Typing latency and memory, including history, are measured on the NFR-01 and NFR-02 fixtures and recorded in `DEVELOPMENT.md`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 5
frs: [FR-11, FR-13]
nfrs: [NFR-01, NFR-02, NFR-03]
risks: [R-01, R-02, R-03, R-12]
constraints: all from spec §5 + plan §3
input_from_previous: "Milestone 4 deliverables: document model, generalised journal"
assessment_inputs: "assessment domain-core gaps 1, 2, 4 to 9"
```

---

### Milestone 6 — Continuous editor and owner check 1

**Target date**: none (D-10); after M2, M3 and M5
**Status**: [~] in progress — built and in draft PR #26 with CI green; MC-03 owner check 1 not performed
**Effort**: XL
**Spec phase**: Phase 6
**FRs in scope**: FR-12, FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-30

**Description**: The whole book is one continuous editable surface with chapter sheets, titles, Enter gestures, core formatting, project window and panes, failure UX and an isolated test library, delivered as a release-profile bundle and checked by the owner on real GNOME.

**Phase transition criteria**:
- [ ] MC-01 — Input-path smokes (keys, cut, paste, drag, delete, Undo) keep buffer and model equal across chapter boundaries with native `GtkTextView` undo disabled; NFR-01 is measured on the release profile.
- [ ] MC-02 — The save-failure smoke keeps the prose visible with a persistent banner and a working save path; the test library is isolated; a release-profile bundle with install steps exists.
- [ ] MC-03 — Owner check 1 on real GNOME Wayland (writing, cross-chapter selection, scroll and resize, IME, Orca, keyboard only) is recorded with no open data-loss defect.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 6
frs: [FR-12, FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-30]
nfrs: [NFR-01, NFR-03, NFR-04, NFR-05, NFR-06, NFR-09]
risks: [R-01, R-02, R-05, R-12, R-14, R-16]
constraints: all from spec §5 + plan §3; experiment 3a verdict decides GtkTextView vs custom widget (D-05)
input_from_previous: "Milestone 2 (catalogs, registry, split shell), Milestone 3 (experiment verdicts), Milestone 5 (session with change report)"
canon: docs/canon/ui-design-bible.md §4, §6.4, §6.8
```

---

### Milestone 7 — Notes, placeholders and Darlings

**Target date**: none (D-10); after owner check 1
**Status**: [ ] not started
**Effort**: M
**Spec phase**: Phase 7
**FRs in scope**: FR-22, FR-23, FR-30

**Description**: Book and chapter notes, placeholders and the Darlings archive are available with their views and pane contents, all recoverable.

**Phase transition criteria**:
- [ ] MC-01 — A placeholder follows moved text and never appears in an export fixture.
- [ ] MC-02 — Darlings restore after a structural change and after a restart; deleted structural items with text land in Darlings.
- [ ] MC-03 — Interrupted notes, placeholder and Darlings operations recover under fault injection; every action has a keyboard path.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 7
frs: [FR-22, FR-23, FR-30]
nfrs: [NFR-03, NFR-04, NFR-05]
risks: [R-13]
constraints: all from spec §5 + plan §3
input_from_previous: "Milestone 6 deliverables: continuous editor, panes, sidecar journal from Milestone 4"
```

---

### Milestone 8 — Outline List and Cards module

**Target date**: none (D-10); after M7
**Status**: [ ] not started
**Effort**: M
**Spec phase**: Phase 8
**FRs in scope**: FR-24, FR-25, FR-05, FR-30

**Description**: Outline List and the Cards module show structure consistent with the manuscript and reorder through the shared session as one Undo step.

**Phase transition criteria**:
- [ ] MC-01 — ROW-01 to ROW-05 checks pass at 1, 2, 4 and 8 columns; a reorder is one Undo step shared with the manuscript view.
- [ ] MC-02 — Each pointer action has a keyboard equivalent with an automated test and an entry in the shortcuts window.
- [ ] MC-03 — With Cards disabled, and with Cards omitted from the build, nothing is lost and the gates stay green.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 8
frs: [FR-24, FR-25, FR-05, FR-30]
nfrs: [NFR-02, NFR-04, NFR-05]
risks: [R-17]
constraints: all from spec §5 + plan §3; Cards is a real module, off by default (OQ-09)
input_from_previous: "Milestone 7 deliverables (Darlings for deleted items), Milestone 6 shell"
canon: docs/canon/ui-design-bible.md (Outline and Cards sections)
```

---

### Milestone 9 — Italian spellcheck

**Target date**: none (D-10); after owner check 1
**Status**: [ ] not started
**Effort**: S
**Spec phase**: Phase 9
**FRs in scope**: FR-26, FR-30

**Description**: On-demand Italian (and English) spelling with suggestions and personal words works offline in the Flatpak and is off at every launch.

**Phase transition criteria**:
- [ ] MC-01 — The offline Flatpak test passes with Italian fixtures (accents, elisions, personal words).
- [ ] MC-02 — No underline appears before the author asks, and spelling is off at every launch.
- [ ] MC-03 — Suggestions and personal words are reachable by keyboard with an automated test.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 9
frs: [FR-26, FR-30]
nfrs: [NFR-06, NFR-08, NFR-09]
risks: [R-10]
constraints: all from spec §5 + plan §3; checker and dictionaries as decided in Milestone 3 (b)
input_from_previous: "Milestone 3 (b) verdict, Milestone 6 editor"
```

---

### Milestone 10 — Page views and owner check 2

**Target date**: none (D-10); after owner check 1
**Status**: [ ] not started
**Effort**: XL
**Spec phase**: Phase 10
**FRs in scope**: FR-27, FR-28, FR-05, FR-30

**Description**: The spike layout core is promoted into the core crate, a new paginated widget with IME and accessible text is built in modules, and the Page views module offers single and facing editable pages sharing the session.

**Phase transition criteria**:
- [ ] MC-01 — Selection, caret, IME preedit, Undo and keyboard navigation (word, line, page, grapheme) work across pages and chapters through the shared session, and accessible text is exposed to Orca.
- [ ] MC-02 — Incremental layout equals full layout in tests; NFR-01 is measured on the page views; Page views omitted from the build keeps the gates green.
- [ ] MC-03 — Owner check 2 on real GNOME Wayland including Orca is recorded with no open data-loss defect.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 10
frs: [FR-27, FR-28, FR-05, FR-30]
nfrs: [NFR-01, NFR-02, NFR-04, NFR-05]
risks: [R-06, R-15, R-17]
constraints: all from spec §5 + plan §3; widget rewritten in modules, only line_pages.rs and incremental.rs reused (assessment pagination-spike); ADR-03 sharing per OQ-17
input_from_previous: "Milestone 3 (c) verdict, Milestone 6 editor and session"
canon: docs/canon/ui-design-bible.md (page geometry and typography)
```

---

### Milestone 11 — Basic PDF preview and export

**Target date**: none (D-10); after owner check 1
**Status**: [ ] not started
**Effort**: M
**Spec phase**: Phase 11
**FRs in scope**: FR-29, FR-30

**Description**: A basic narrative book can be previewed and exported to PDF offline in the sandbox, with preview and PDF sharing one composition.

**Phase transition criteria**:
- [ ] MC-01 — The fixture PDF has the expected pages, embedded fonts and selectable text, and the preview matches it.
- [ ] MC-02 — Export is cancellable and never overwrites silently.
- [ ] MC-03 — The export runs offline inside the Flatpak sandbox smoke.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 11
frs: [FR-29, FR-30]
nfrs: [NFR-08, NFR-09]
risks: [R-09]
constraints: all from spec §5 + plan §3; Typst mode as decided in Milestone 3 (b); never per keystroke
input_from_previous: "Milestone 3 (b) verdict, Milestone 4 document model, Milestone 6 editor"
```

---

### Milestone 12 — First user-test candidate

**Target date**: none (D-10); after M8, M9, M11 and owner check 2
**Status**: [ ] not started
**Effort**: M
**Spec phase**: Phase 12
**FRs in scope**: FR-01 to FR-30 (verification)

**Description**: The candidate meets every item of the `docs/IMPLEMENTATION.md` bar, with full gates, audit, licence inventory, install and isolation steps, acceptance checklist and known limitations.

**Phase transition criteria**:
- [ ] MC-01 — Every item of the `docs/IMPLEMENTATION.md` candidate bar is evidenced in `DEVELOPMENT.md`, and delivered BEN task limits are met in keyboard tests.
- [ ] MC-02 — Licence inventory, dependency audit and all `AGENTS.md` §5 gates are green on the exact candidate commit, built offline in release profile.
- [ ] MC-03 — Install and isolation steps, the manual acceptance checklist and known limitations are written; no known critical defect; the owner accepts the candidate.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 12
frs: [FR-01, FR-02, FR-03, FR-04, FR-05, FR-06, FR-07, FR-08, FR-09, FR-10, FR-11, FR-12, FR-13, FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-22, FR-23, FR-24, FR-25, FR-26, FR-27, FR-28, FR-29, FR-30]
nfrs: [NFR-01, NFR-02, NFR-03, NFR-04, NFR-05, NFR-06, NFR-07, NFR-08, NFR-09]
risks: [R-14, R-18]
constraints: all from spec §5 + plan §3; verification only, no new features
input_from_previous: "Milestones 7 to 11 deliverables and owner check 2 record"
```

---

### Milestone 13 — Core completion (outline)

**Target date**: none (D-10); after M12, re-specified first
**Status**: [ ] not started
**Effort**: XL
**Spec phase**: Phase 13
**FRs in scope**: FR-31

**Description**: The always-on core is completed: library and onboarding with portals, snapshots, backups, Find and Replace, editorial pages and Parts, preferences.

**Phase transition criteria**:
- [ ] MC-01 — A revised LP-spec details Phase 13 with first-test feedback incorporated, and portal file access (LIB-06, PKG-04) is validated first (R-19).
- [ ] MC-02 — Every FR-31 requirement has a passing gate recorded in `DEVELOPMENT.md`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 13
frs: [FR-31]
nfrs: [NFR-03, NFR-04]
risks: [R-19]
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01)
input_from_previous: "Milestone 12 candidate and first user-test findings"
```

---

### Milestone 14 — Remaining feature modules (outline)

**Target date**: none (D-10); after M13, parallel with M15
**Status**: [ ] not started
**Effort**: XL
**Spec phase**: Phase 14
**FRs in scope**: FR-32, FR-05

**Description**: The remaining optional features are delivered as independent modules until all 15 of OPT-01 exist.

**Phase transition criteria**:
- [ ] MC-01 — All 15 OPT-01 modules exist, each off by default, omittable and without dependency on another module.
- [ ] MC-02 — CI builds the core alone, each module alone, all modules and each declared profile (R-17).

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 14
frs: [FR-32, FR-05]
nfrs: [NFR-04, NFR-05, NFR-07]
risks: [R-17]
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01)
input_from_previous: "Milestone 13 deliverables"
```

---

### Milestone 15 — Import, export, publication, languages (outline)

**Target date**: none (D-10); after M13, parallel with M14
**Status**: [ ] not started
**Effort**: L
**Spec phase**: Phase 15
**FRs in scope**: FR-33, FR-34

**Description**: Import and export reach the specification's full set, including NEO library import, and all baseline interface languages and dictionaries are delivered.

**Phase transition criteria**:
- [ ] MC-01 — IMP-01 to IMP-04 and EXP-01 to EXP-08 pass their specification acceptance criteria on synthetic fixtures.
- [ ] MC-02 — All LNG-01 languages have complete catalogs and all LNG-04 dictionaries are bundled with audited licences.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 15
frs: [FR-33, FR-34]
nfrs: [NFR-06, NFR-08, NFR-09]
risks: [R-09, R-10]
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01); NEO is read-only
input_from_previous: "Milestone 13 deliverables"
```

---

### Milestone 16 — Stesura 1.0 (outline)

**Target date**: none (D-10); after M14 and M15
**Status**: [ ] not started
**Effort**: L
**Spec phase**: Phase 16
**FRs in scope**: FR-35

**Description**: Parity audit, hardening and the release pipeline deliver Stesura 1.0 against specification §19.3.

**Phase transition criteria**:
- [ ] MC-01 — E2E-01 to E2E-20 pass and the NEO parity audit is recorded.
- [ ] MC-02 — PKG, SEC and CI requirements are green, branch protection is configured (R-18), and the owner authorises the release.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 16
frs: [FR-35]
nfrs: [NFR-07, NFR-08, NFR-09]
risks: [R-18]
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01); release needs owner authorization
input_from_previous: "Milestones 14 and 15 deliverables"
```

---

## 7. Definition of Done

- [ ] All milestone phase-transition criteria (M1 to M16) are met with evidence recorded in `DEVELOPMENT.md` on the exact candidate commits.
- [ ] Both owner checks and the first user test are recorded, and all open questions from spec §8 are resolved or explicitly deferred with an ADR.
- [ ] Milestones 13 to 16 have been re-specified after the first user test and their revised briefs applied.
- [ ] Specification, ADRs, `docs/IMPLEMENTATION.md` and command documentation reflect the delivered state.
- [ ] The owner has authorised the 1.0 release.

---

## 8. Plan Changes

<!-- Append-only log of deviations. Include SP-originated deviations that
     affect downstream milestones. -->

<!-- Format: - YYYY-MM-DD — source (SP-xxx / manual) — what changed — impact on plan -->

- 2026-12-22 — manual (owner) — ADR-15 approved in a revised text (Pandoc Markdown subset with bold, section markers, inline placeholders, one TOML-headed file per item) — the M4 code merged as 208dcf8 implements the first text and must be reworked, with MC-01 and MC-02 re-evidenced, before M4 closes and M5 starts.

- 2026-12-23 — owner statement — M3 experiments (a) chapter sheets on GtkTextView and (c) custom widget with IME/accessible text were both reported successful by the owner; the written verdict is not yet in DEVELOPMENT.md (the 2026-12-22 checkpoint still lists them PENDING). Markers M1 to M5 flipped to [x] by the orchestrator (M1, M2, M4, M5 merged in main; M3 per the owner statement) — impact: M6 keeps GtkTextView (D-05) unless the recorded verdict says otherwise
