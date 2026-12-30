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
**Revised**: 2026-12-26 (scope of Milestones 13 to 15 and new Milestone 14S; see §8)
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
| Milestone 6A is added between owner check 1 and the first-test tools (2026-12-24) | Spec D-11, D-12, R-22: the shell must host later views, pane sections, menus and settings before five milestones extend it at once | Seventeen milestones; the interface lanes of M7 to M11 wait for the 6A hosts, their core lanes do not |
| Milestones are split into lanes, and core lanes start before interface lanes (2026-12-24) | Owner request to parallelise; the core is GTK-free and owns no shell file | Each lane is one branch and one draft PR with its own tests; the SP-plan confirms file ownership; this refines, and does not undo, "one milestone per spec phase" |
| The mockups in `design/mockups/` are checked in every interface milestone (2026-12-24) | Spec D-11, §5.4 | Each brief carries a `mockups:` key; each interface milestone has a criterion for the recorded check |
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
| Mockups | spec §5.4, D-11 | Interface work is compared with `design/mockups/` (index in its `README.md`) from a real run of the candidate, one recorded result per mockup; composition only, not pixels; elements of a later milestone stay absent; mockups change only with owner approval |
| Lanes | spec §6.2, R-22 | One lane, one branch, one draft PR; a lane edits only its own modules and registers through the 6A hosts; `src/ui/accelerators.rs` and `po/` are the only shared files and are merged one lane at a time |
| Branch policy | spec §5.3 | Short-lived branches, draft PRs into main; merge, release and Flathub publication need owner authorization |
| Scope before the first test | spec §2 Non-Goals 3 to 5 | Nothing beyond the `docs/IMPLEMENTATION.md` candidate bar; Italian and English only; basic PDF only; no import |

---

## 4. Criticalities & Dependencies

### Critical path

- **CP-01** — Milestone 1 (core crate with intact CI and container): every other milestone depends on it; a silent CI narrowing here (R-07) invalidates all later gates.
- **CP-02** — Milestones 4 → 5 (content model freeze, then GTK-free session with grouping and off-thread flush): the longest chain into the editor; M6 cannot start without both.
- **CP-03** — Milestone 6 and owner check 1: the fan-out point for M7 to M11; a fallback to a custom widget (R-05) lengthens this item by pulling IME and accessibility work forward.
- **CP-05** — Milestone 6A hosts: every interface lane of M7 to M11 registers through them; until they are merged, only core lanes can progress.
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
| OQ-06 / OQ-07 / OQ-08 | The first test requires STO-01 to STO-05 and STO-10, NOT-01/02/04/05 and EDT-01/03; snapshots, backups and Find and Replace are in M13, footnotes in M14. |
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
| R-21 | Mockup check per interface milestone with the spec §5.4 rules; M12 and M16 repeat it on everything delivered. |
| R-22 | M6A lane A builds the hosts first; lanes own their modules; shared files are limited to the shortcut table and the catalogs. |
| R-23 | The gap map below assigns every mockup element to one milestone; M6A MC-01 tests that empty hosts show nothing. |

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
    M6A Shell hosts and mockups   :m6a, after c1, 1d
    section First-test tools
    M7 Notes and Darlings         :m7, after c1, 1d
    M8 Outline and Cards          :m8, after m7, 1d
    M9 Italian spelling           :m9, after c1, 1d
    M10 Page views                :m10, after c1, 1d
    Owner check 2                 :milestone, c2, after m10, 0d
    M11 PDF preview and export    :m11, after c1, 1d
    M12 First user-test candidate :m12, after m6a m8 m9 m11 c2, 1d
    section After the first test (outline)
    M13 Core completion           :m13, after m12, 1d
    M14 Feature modules           :m14, after m13, 1d
    M15 Import, export, languages :m15, after m13, 1d
    M14S Screenplay               :m14s, after m14, 1d
    M16 Release 1.0               :m16, after m14s m15, 1d
```

The bars of M7, M9, M10 and M11 start at owner check 1 because their core lanes do; their interface lanes start when the M6A hosts are merged (§6, "Parallel work").

---

## 6. Milestones

Target dates are "none (D-10)"; ordering is by the dependencies above. Effort is relative size only.

### Parallel work

A lane is a part of a milestone that is built and tested on its own branch. Lanes named "core" are GTK-free and live in `crates/stesura-core`; the others live in `src/ui`. The lane lists below are the intended split: the SP-plan of each milestone confirms which files each lane owns before work starts, and raises a conflict here in §8.

Rules:

1. A lane edits its own modules. It reaches the shell only by registering a view, a MARGIN section, a menu entry or a settings page through the M6A hosts.
2. `src/ui/accelerators.rs` and `po/` are shared by necessity. A lane rebases on main before it touches them and merges them last.
3. Core lanes never wait for interface lanes. An interface lane waits for the core lane it shows, and for the M6A hosts.
4. Every lane passes the `AGENTS.md` §5 gates on its own candidate commit; an interface lane also records its mockup check.

What can run at the same time:

| Wave | Starts when | Lanes that run together |
|------|-------------|-------------------------|
| A | Owner check 1 recorded | 6A-A hosts, 6A-B Preferences; 7-A, 7-B, 7-C core; 9-A core; 10-A layout core; 11-A composition |
| B | 6A-A merged | 6A-C alignment, 6A-D check; 7-D, 7-E, 7-F interface (each after its core lane); 9-B; 10-B, 10-C widget; 11-B |
| C | M7 closed | 8-A core, then 8-B and 8-C together; 10-D and 11-C integration as their lanes finish |
| D | M8, M9, M11 closed and owner check 2 recorded | M12 verification |
| E | M12 accepted, M13 re-specified | 13-A portals first; 13-D to 13-H at once; 13-B and 13-C after 13-A |
| F | M13 closed | 15-A NEO import and wave 14-1 first; then waves 14-2 and 14-3, and 15-B and 15-C, alongside |
| G | M14 closed | M14S; 15-D after 15-C; 15-E last, when the strings of M14S are final |

### Mockup gap map

Differences between the build on main at `0c66aed` and the mockups, found by reading the code on 2026-12-24 (the application was not run). "Built" screens have no gap of composition known from the code and get their first recorded check in lane 6A-D.

| ID | Gap | Mockups | Requirements | Milestone · lane |
|----|-----|---------|--------------|------------------|
| G-01 | No view stack or switcher; only the Manuscript view exists (closed for Notes and Darlings by M7, Outline in M8) | 01, 14 to 17 | UX-14, FR-19 | 6A-A (host); switcher visible from 7-D |
| G-02 | MARGIN shows only the chapter title and word count; it cannot host sections | 01 | UX-14 | 6A-A |
| G-03 | Chapter row menu has only Move up and Move down, in one group | 08 | DOC-05 | 6A-A (groups), 6A-C (Rename) |
| G-04 | Main menu has only the Format and Chapter sections | 12 | UX-14, KEY-06 | 6A-A (sections); entries arrive with their features |
| G-05 | No Preferences window or Features page | 21 | OPT-01, OQ-09 | 6A-B |
| G-06 | Labels read "New chapter", "Move up", "Move down" | 06, 08 | D-12 | 6A-C |
| G-07 | Corner status has no short form for a narrow desk margin | 01 | UX-16, D-12 | 6A-C |
| G-08 | No screen has a recorded comparison with its mockup | 01 to 03, 09, 23 to 28 | FR-38 | 6A-D |
| G-09 | Closed by M7. No Notes view, notes page link or chapter note under the BOOK rows | 01, 14 | NOT-01 | 7-A, 7-D |
| G-10 | Closed by M7. No placeholders: popover, MARGIN section, New Placeholder | 01, 11 | NOT-02 | 7-B, 7-E |
| G-11 | Closed by M7. No Darlings view, "Darlings from this chapter" section or Move to Darlings | 01, 08, 17 | NOT-04, NOT-05 | 7-C, 7-F |
| G-12 | Closed by M8. No Outline list | 16 | OUT-01, OUT-03, OUT-04 | 8-A, 8-B |
| G-13 | Closed by M8. No Outline cards | 15 | OUT-02, OUT-05, ROW-01 to ROW-05 | 8-A, 8-C |
| G-14 | Closed by M9. Spelling interface; no mockup | none | LNG-03 | 9-B |
| G-15 | Page views: nothing built and no mockup | none | PAG-01, PAG-02 | 10-B to 10-D |
| G-16 | Preview and PDF export: nothing built and no mockup | none (12 for the menu entry) | PAG-04, EXP-01 | 11-B, 11-C |
| G-17 | Closed by M13-D. No page kinds or Parts in the core; plain "New chapter" row instead of the split button and its menu; no app-chosen placement | 06, 07 | DOC-04, D-12 | 13-D |
| G-18 | Closed by M13-D. No Page Kind… item | 08 | DOC-04 | 13-D |
| G-19 | Closed by M13. No Find and Replace or header search button | 10 | FIND-01 | 13-E |
| G-20 | Closed by 13-F, except the drop cap in the continuous view (T-3, `CANON GAP`) | 04, 05, 22 | UX-05, UX-06, EDT-04 | 13-F |
| G-21 | Closed by 13-F for the pages General, Page and Shortcuts, except the language of the interface (OPT-02; it comes with LNG-01) and the opening of new books (13-B) | 21, 22 | OPT-02, OPT-04, UX-10 | 13-F |
| G-22 | No onboarding | 20 | LIB-01 | 13-B |
| G-23 | Library is a title field, a button and a plain list | 18, 19 | LIB-02 to LIB-04, COV-01 | 13-C, with generated covers; imported and painted covers in 14-3 |
| G-24 | Closed by M14, wave 14-1. No goals popover; no "today" count in the corner status | 01, 13 | GOA-01, GOA-02 | M14, wave 14-1 |
| G-25 | Closed by M14, wave 14-1. No sentence or paragraph focus, typewriter scrolling | 04 | EDT-08 | M14, wave 14-1 |
| G-26 | Closed by M8. No section cards at the top of MARGIN | 01 | OUT-08, D-12 | 8-D |
| G-27 | Closed by M14, wave 14-1. No loose cards pane | 15, 40 to 45 | OUT-06, OUT-07, OUT-09 | 14-1 |
| G-28 | Closed by 15-C | 08 | EXP-02 | 15-C |

G-09 is "not found by a search", not a full reading of `src/ui/book_pane.rs`; the M7 SP-spec confirms it.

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
**Status**: [x] completed — built (PR #26), start-up fixed (PR #28); owner check 1 reported done by the owner on 2026-12-24 (Flatpak of the last main commit, all rows run, Orca fine); per-row results and sign-off not yet written in `docs/testing/owner-check-1.md`
**Effort**: XL
**Spec phase**: Phase 6
**FRs in scope**: FR-12, FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-30

**Description**: The whole book is one continuous editable surface with chapter sheets, titles, Enter gestures, core formatting, project window and panes, failure UX and an isolated test library, delivered as a release-profile bundle and checked by the owner on real GNOME.

**Phase transition criteria**:
- [ ] MC-01 — Input-path smokes (keys, cut, paste, drag, delete, Undo) keep buffer and model equal across chapter boundaries with native `GtkTextView` undo disabled; NFR-01 is measured on the release profile.
- [ ] MC-02 — The save-failure smoke keeps the prose visible with a persistent banner and a working save path; the test library is isolated; a release-profile bundle with install steps exists.
- [x] MC-03 — Owner check 1 on real GNOME Wayland (writing, cross-chapter selection, scroll and resize, IME, Orca, keyboard only) is recorded with no open data-loss defect.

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

### Milestone 6A — Shell hosts and mockup alignment

**Target date**: none (D-10); after owner check 1, first in wave A
**Status**: [ ] not started
**Effort**: S
**Spec phase**: Phase 6A
**FRs in scope**: FR-36, FR-37, FR-38, FR-30

**Description**: The project window gains the hosts through which later milestones add views, MARGIN sections, menu entries and feature settings without editing the same files; the labels, the chapter row menu and the corner status follow the decisions of 2026-12-24; every screen already built gets its first recorded comparison with its mockup.

**Mockups**: 01, 02, 03, 09, 12, 21, 23, 24, 25, 26, 27, 28 (and 08 for the menu groups and Rename).

**Lanes**:
- **6A-A — Hosts** (first; G-01 to G-04): view stack with a switcher that appears with the second view; MARGIN as an ordered list of sections; grouped chapter row menu and main menu.
- **6A-B — Preferences** (parallel with A; G-05): Preferences window with the Features page built from the feature registry; the entry is absent while no module exists.
- **6A-C — Alignment** (after A; G-06, G-07): header capitalisation in labels and catalogs, Rename in the row menu, short corner status.
- **6A-D — First mockup check** (after C; G-08): recorded comparison of the built screens, by the smoke run under Xvfb or on real GNOME.

**Phase transition criteria**:
- [ ] MC-01 — With no optional module compiled, no switcher, MARGIN section, menu entry or Preferences entry appears for a feature that does not exist; tests register a test-only view, section, menu entry and module through each host without a change to the host's file.
- [ ] MC-02 — Labels use header capitalisation in English and Italian, Rename works from the chapter row menu by keyboard, and the corner status takes its short form when the desk margin is narrow; the shortcuts window lists every new action.
- [ ] MC-03 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md` for every mockup listed above, with the means of capture; each deviation is fixed or logged as a `CANON GAP`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 6A
frs: [FR-36, FR-37, FR-38, FR-30]
nfrs: [NFR-04, NFR-05, NFR-06]
risks: [R-21, R-22, R-23]
constraints: all from spec §5 + plan §3; no control for a feature that does not exist (spec §5.3)
input_from_previous: "Milestone 6 deliverables: project window, BOOK and MARGIN panes, feature registry from Milestone 2, owner check 1 record"
canon: docs/canon/ui-design-bible.md §6.1, §6.2, §6.3, §6.9
mockups: [01, 02, 03, 08, 09, 12, 21, 23, 24, 25, 26, 27, 28]
gaps: [G-01, G-02, G-03, G-04, G-05, G-06, G-07, G-08]
lanes: [6A-A hosts, 6A-B preferences, 6A-C alignment, 6A-D mockup check]
```

---

### Milestone 7 — Notes, placeholders and Darlings

**Target date**: none (D-10); core lanes after owner check 1, interface lanes after M6A lane A
**Status**: [ ] built on 2026-12-25, merged as PR #43: see "Milestone 7 mockup check" in `DEVELOPMENT.md` for evidence and open points
**Effort**: M
**Spec phase**: Phase 7
**FRs in scope**: FR-22, FR-23, FR-30

**Description**: Book and chapter notes, placeholders and the Darlings archive are available with their views and pane contents, all recoverable.

**Mockups**: 01 (BOOK chapter notes; MARGIN Placeholders, Darlings from this chapter; the notes page link was built and then removed by the owner on 2026-12-26), 08 (Move to Darlings), 11, 14, 17.

**Lanes**:
- **7-A — Notes, core** (wave A; G-09): book and chapter notes with their journaled files.
- **7-B — Placeholders, core** (wave A; G-10): anchored placeholders that follow moved text and never export.
- **7-C — Darlings, core** (wave A; G-11): archive, restore, and deleted structural items with text.
- **7-D — Notes interface** (after 7-A and 6A-A): Notes view, chapter note under each BOOK row; the view switcher becomes visible.
- **7-E — Placeholders interface** (after 7-B and 6A-A): popover on the page, MARGIN section, New Placeholder (its row in MARGIN was removed by the owner on 2026-12-26).
- **7-F — Darlings interface** (after 7-C and 6A-A): Darlings view, MARGIN section with Restore, Move to Darlings in the row menu.

**Phase transition criteria**:
- [ ] MC-01 — A placeholder follows moved text and never appears in an export fixture.
- [ ] MC-02 — Darlings restore after a structural change and after a restart; deleted structural items with text land in Darlings.
- [ ] MC-03 — Interrupted notes, placeholder and Darlings operations recover under fault injection; every action has a keyboard path.
- [ ] MC-04 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md` for the mockups of this milestone, with the means of capture; each deviation is fixed or logged as a `CANON GAP`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 7
frs: [FR-22, FR-23, FR-30]
nfrs: [NFR-03, NFR-04, NFR-05]
risks: [R-13]
constraints: all from spec §5 + plan §3
input_from_previous: "Milestone 6 deliverables: continuous editor, panes, sidecar journal from Milestone 4"
canon: docs/canon/ui-design-bible.md §6.3, §6.7
mockups: [01, 08, 11, 14, 17]
gaps: [G-09, G-10, G-11]
lanes: [7-A notes core, 7-B placeholders core, 7-C Darlings core, 7-D notes interface, 7-E placeholders interface, 7-F Darlings interface]
```

---

### Milestone 8 — Outline List and Cards module

**Target date**: none (D-10); after M7
**Status**: [ ] built on 2026-12-26 (lanes 8-A to 8-D): see "Milestone 8 mockup check" and the sections of the lanes in `DEVELOPMENT.md` for evidence and open points
**Effort**: M
**Spec phase**: Phase 8
**FRs in scope**: FR-24, FR-25, FR-05, FR-30

**Description**: Outline List and the Cards module show structure consistent with the manuscript and reorder through the shared session as one Undo step.

**Mockups**: 01 (section cards in MARGIN), 15 (without the loose cards pane, which is M14), 16.

**Lanes**:
- **8-A — Outline, core** (after M7; G-12, G-13): reorder, section and chapter conversion as single Undo steps through the session.
- **Names in the interface** (owner, 2026-12-25 and 26): the view is Structure (Struttura), the list is Outline (Scaletta), the cards are Corkboard (Bacheca).
- **8-B — Outline List** (after 8-A; parallel with 8-C): the always-present list view, registered in the view stack.
- **8-C — Cards module** (after 8-A; parallel with 8-B): the card view as a Cargo feature, off by default, enabled from the Features page of 6A-B.
- **8-D — Side cards** (after 8-C; G-26, OUT-08; moved here from M14 by the owner on 2026-12-26): in the manuscript view, the top of MARGIN shows the card of the caret's chapter and those of its sections, as NEO does (`sideCardsUpdate` in `app/cards.js`). Their text is edited in place and is the same note as on the card and in the BOOK pane; the card of the caret's section is outlined. The group is headed Sections (Sezioni), and the row New Section (Nuova sezione) at the bottom of the pane adds an empty section to the current chapter, in place of the removed "New Placeholder". The note of a section is its Sketch (Traccia), with the prompt "What happens in this section?" ("Che cosa succede in questa sezione?"). These names are approved by the owner (2026-12-26). The chapter's own note is a Sketch (Traccia) too. The sketch of a section in grey on the page (ghost and walking notes, the rest of OUT-08) is part of this lane. The group exists only with the Cards feature on.

**Phase transition criteria**:
- [ ] MC-01 — ROW-01 to ROW-05 checks pass at 1, 2, 4 and 8 columns; a reorder is one Undo step shared with the manuscript view.
- [ ] MC-02 — Each pointer action has a keyboard equivalent with an automated test and an entry in the shortcuts window.
- [ ] MC-03 — With Cards disabled, and with Cards omitted from the build, nothing is lost and the gates stay green.
- [ ] MC-04 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md` for the mockups of this milestone, with the means of capture; each deviation is fixed or logged as a `CANON GAP`.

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
mockups: [01, 15, 16]
gaps: [G-12, G-13, G-26]
lanes: [8-A outline core, 8-B outline list, 8-C cards module, 8-D side cards]
```

---

### Milestone 9 — Italian spellcheck

**Target date**: none (D-10); after owner check 1
**Status**: [x] completed on 2026-12-26: see "Milestone 9, lane 9-B" in `DEVELOPMENT.md` for evidence and open points
**Effort**: S
**Spec phase**: Phase 9
**FRs in scope**: FR-26, FR-30

**Description**: On-demand Italian (and English) spelling with suggestions and personal words works offline in the Flatpak and is off at every launch.

**Mockups**: none. No mockup exists for this milestone: the interface follows the design bible and the check records "no mockup", unless the owner approves a mockup first (spec §5.4, point 8).

**Lanes**:
- **9-A — Checker, core** (wave A): the checker, dictionaries and personal words, offline.
- **9-B — Spelling interface** (after 9-A and 6A-A; G-14): on-demand underline, suggestions and personal words by keyboard, menu entry through the main menu host.

**Phase transition criteria**:
- [x] MC-01 — The offline Flatpak test passes with Italian fixtures (accents, elisions, personal words). Seen on e3db349: the build without downloads, then the smoke in the sandbox, which has no network permission, in English and in Italian ([run](https://github.com/paolo-santucci/stesura/actions/runs/51876033263)).
- [x] MC-02 — No underline appears before the author asks, and spelling is off at every launch.
- [x] MC-03 — Suggestions and personal words are reachable by keyboard with an automated test.
- [x] MC-04 — The mockup check of spec §5.4 is recorded as "no mockup", or against a mockup the owner approved for this milestone.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 9
frs: [FR-26, FR-30]
nfrs: [NFR-06, NFR-08, NFR-09]
risks: [R-10]
constraints: all from spec §5 + plan §3; checker and dictionaries as decided in Milestone 3 (b)
input_from_previous: "Milestone 3 (b) verdict, Milestone 6 editor"
mockups: []
gaps: [G-14]
lanes: [9-A checker core, 9-B spelling interface]
```

---

### Milestone 10 — Page views and owner check 2

**Target date**: none (D-10); after owner check 1
**Status**: [ ] built on 2026-12-26 (lanes 10-A to 10-D); open: owner check 2, which only the owner can do ([checklist](../testing/owner-check-2.md)). Evidence in `DEVELOPMENT.md`
**Effort**: XL
**Spec phase**: Phase 10
**FRs in scope**: FR-27, FR-28, FR-05, FR-30

**Description**: The spike layout core is promoted into the core crate, a new paginated widget with IME and accessible text is built in modules, and the Page views module offers single and facing editable pages sharing the session.

**Mockups**: none for the page views. No mockup exists for this milestone: the interface follows the design bible and the check records "no mockup", unless the owner approves a mockup first (spec §5.4, point 8). Mockup 22 shows the page settings; only the settings this milestone needs are delivered here, the rest in M13.

**Lanes**:
- **10-A — Layout core** (wave A): the spike's line packing and incremental reflow promoted into the core crate.
- **10-B — Paginated widget, input** (after 10-A; parallel with 10-C): drawing, caret, selection, keyboard and pointer navigation, IME preedit.
- **10-C — Paginated widget, accessible text** (after 10-A; parallel with 10-B): the Orca path.
- **10-D — Page views module** (after 10-B, 10-C and 6A-A; G-15): single and facing views as a Cargo feature sharing the session, enabled from the Features page.

**Phase transition criteria**:
- [x] MC-01 — Selection, caret, IME preedit, Undo and keyboard navigation (word, line, page, grapheme) work across pages and chapters through the shared session, and accessible text is exposed to Orca.
- [x] MC-02 — Incremental layout equals full layout in tests; NFR-01 is measured on the page views; Page views omitted from the build keeps the gates green.
- [ ] MC-03 — Owner check 2 on real GNOME Wayland including Orca is recorded with no open data-loss defect.
- [ ] MC-04 — The mockup check of spec §5.4 is recorded as "no mockup", or against a mockup the owner approved for this milestone, and owner check 2 includes the side-by-side look at the mockups of the delivered screens.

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
mockups: []
gaps: [G-15]
lanes: [10-A layout core, 10-B widget input, 10-C widget accessible text, 10-D page views module]
```

---

### Milestone 11 — Basic PDF preview and export

**Target date**: none (D-10); after owner check 1
**Status**: [x] implemented 2026-12-26; evidence in `DEVELOPMENT.md`
**Effort**: M
**Spec phase**: Phase 11
**FRs in scope**: FR-29, FR-30

**Description**: A basic narrative book can be previewed and exported to PDF offline in the sandbox, with preview and PDF sharing one composition.

**Mockups**: none for the preview. No mockup exists for this milestone: the interface follows the design bible and the check records "no mockup", unless the owner approves a mockup first (spec §5.4, point 8). Mockup 12 shows where the export entry sits in the main menu.

**Lanes**:
- **11-A — Composition, core** (wave A): the derived Typst source from the document model.
- **11-B — Typst process and export** (after 11-A): controlled, cancellable run, no silent overwrite, sandbox smoke.
- **11-C — Preview interface** (after 11-B and 6A-A; G-16): in-app preview and the export entry through the main menu host.

**Phase transition criteria**:
- [x] MC-01 — The fixture PDF has the expected pages, embedded fonts and selectable text, and the preview matches it.
- [x] MC-02 — Export is cancellable and never overwrites silently.
- [x] MC-03 — The export runs offline inside the Flatpak sandbox smoke.
- [x] MC-04 — The mockup check of spec §5.4 is recorded as "no mockup", or against a mockup the owner approved for this milestone.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 11
frs: [FR-29, FR-30]
nfrs: [NFR-08, NFR-09]
risks: [R-09]
constraints: all from spec §5 + plan §3; Typst mode as decided in Milestone 3 (b); never per keystroke
input_from_previous: "Milestone 3 (b) verdict, Milestone 4 document model, Milestone 6 editor"
mockups: [12]
gaps: [G-16]
lanes: [11-A composition core, 11-B Typst process and export, 11-C preview interface]
```

---

### Milestone 12 — First user-test candidate

**Target date**: none (D-10); after M6A, M8, M9, M11 and owner check 2
**Status**: [ ] candidate b027193 ready for the owner's test on 2026-12-26, not accepted; evidence in `DEVELOPMENT.md`
**Effort**: M
**Spec phase**: Phase 12
**FRs in scope**: FR-01 to FR-30, FR-36 to FR-38 (verification)

**Description**: The candidate meets every item of the `docs/IMPLEMENTATION.md` bar, with full gates, audit, licence inventory, install and isolation steps, acceptance checklist and known limitations.

**Mockups**: every mockup with a screen delivered by M6 to M11, checked once more on the candidate.

**Phase transition criteria**:
- [x] MC-01 — Every item of the `docs/IMPLEMENTATION.md` candidate bar is evidenced in `DEVELOPMENT.md`, and delivered BEN task limits are met in keyboard tests.
- [x] MC-02 — Licence inventory, dependency audit and all `AGENTS.md` §5 gates are green on the exact candidate commit, built offline in release profile.
- [ ] MC-03 — Install and isolation steps, the manual acceptance checklist and known limitations are written; no known critical defect; the owner accepts the candidate.
- [x] MC-04 — One mockup check of spec §5.4 on the exact candidate covers every delivered screen; every element still missing against the mockups is listed in the known limitations with the milestone that delivers it.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 12
frs: [FR-01, FR-02, FR-03, FR-04, FR-05, FR-06, FR-07, FR-08, FR-09, FR-10, FR-11, FR-12, FR-13, FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-22, FR-23, FR-24, FR-25, FR-26, FR-27, FR-28, FR-29, FR-30]
nfrs: [NFR-01, NFR-02, NFR-03, NFR-04, NFR-05, NFR-06, NFR-07, NFR-08, NFR-09]
risks: [R-14, R-18]
constraints: all from spec §5 + plan §3; verification only, no new features
input_from_previous: "Milestones 7 to 11 deliverables and owner check 2 record"
mockups: all delivered
```

---

### Milestone 13 — Core completion (outline)

**Target date**: none (D-10); after M12, re-specified first
**Status**: [ ] in progress: all lanes are in main, MC-01 and MC-02 are open
**Effort**: XL
**Spec phase**: Phase 13
**FRs in scope**: FR-31

**Description**: The always-on core is completed: library and onboarding with portals, snapshots, backups, Find and Replace, editorial pages and Parts, preferences.

**Agreed scope**: `docs/specs/lp-20261226-m13-m15-clarification.md`, section 4. It is scope, not a design: no code starts from it.

**Mockups**: 04 (Night profile), 05, 06, 07, 08 (Page Kind…), 10, 18, 19, 20, 21, 22. 18 and 19 have abstract covers since 2026-12-26, and 29 shows their variants; the owner approved them.

**Lanes** (outline; confirmed when the milestone is re-specified):
- **13-A — Portal file access and library folder** (first; R-19).
- **13-B — Onboarding** (after 13-A; G-22).
- **13-C — Bookshelf** (after 13-A; G-23): shelves, search, details, rename, delete with Undo and then the system trash, and generated covers. Several authors, Duplicate and Reshelve are in M14.
- **13-D — Page kinds and Parts** (independent; G-17, G-18): the kinds and their ordering rules in the core, then the split button "New Chapter" with its menu, app-chosen placement with Undo and toast, and Page Kind… in the row menu (bible §6.3).
- **13-E — Find and Replace** (independent; G-19).
- **13-F — Page profiles and Preferences** (independent; G-20, G-21): a page that follows the system style until the author chooses, Paper, Night and Light, Brighter Interface, the six body fonts, drop cap, and the Preferences pages beyond Features. The word count takes the rules of 2026-12-26.
- **13-G — Snapshots and backups** (independent).
- **13-H — Full screen, About and contextual shortcuts** (independent).

**Phase transition criteria**:
- [ ] MC-01 — A revised LP-spec details Phase 13 with first-test feedback incorporated, and portal file access (LIB-06, PKG-04) is validated first (R-19).
- [ ] MC-02 — Every FR-31 requirement has a passing gate recorded in `DEVELOPMENT.md`. Reviewed on 2026-12-27, and on 2026-12-30 for the donation link (UX-10), which is there: open for reading a slow disk away from the main thread when a book opens and when the shelf is built again (STO-11, before E2E-11 of Milestone 16).
- [x] MC-04 — The file format is frozen: footnotes, alignment, LitRPG boxes and page kinds have their syntax (ADR-15 amendment approved by the owner), and `docs/FILE-FORMAT.md` says that every later change converts the books after a backup.
- [x] MC-03 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md` for the mockups of this milestone, with the means of capture; each deviation is fixed or logged as a `CANON GAP`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 13
frs: [FR-31]
nfrs: [NFR-03, NFR-04]
risks: [R-19]
scope: docs/specs/lp-20261226-m13-m15-clarification.md §4, §7
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01)
input_from_previous: "Milestone 12 candidate and first user-test findings"
canon: docs/canon/ui-design-bible.md §4.1, §6.3, §6.6, §6.9
mockups: [04, 05, 06, 07, 08, 10, 18, 19, 20, 21, 22, 29]
gaps: [G-17, G-18, G-19, G-20, G-21, G-22, G-23]
lanes: [13-A portals, 13-B onboarding, 13-C bookshelf, 13-D page kinds and Parts, 13-E find and replace, 13-F page profiles and preferences, 13-G snapshots and backups, 13-H full screen and About]
```

---

### Milestone 14 — Feature modules for prose (outline)

**Target date**: none (D-10); after M13, parallel with M15
**Status**: [ ] not started
**Effort**: XL
**Spec phase**: Phase 14
**FRs in scope**: FR-32, FR-05

**Description**: The optional features for prose are delivered as independent modules. Screenplay is Milestone 14S; the module More Exports is delivered by Milestone 15 with its formats.

**Agreed scope**: `docs/specs/lp-20261226-m13-m15-clarification.md`, section 5. It is scope, not a design: no code starts from it.

**Mockups**: 01 ("today" count), 04 (sentence focus), 13 and 30 to 34 (goals and sprints; 30 to 34 approved by the owner on 2026-12-27), 15 (loose cards) and 40 to 45 (the rest of the Corkboard, approved by the owner on 2026-12-27), 18 and 19 (imported and painted covers). For waves 14-2 and 14-3, 36 to 39, 46, 47, 57 to 62, 64 to 72, 82 and 84, approved by the owner on 2026-12-28. A module without a mockup needs one, or the owner's word that the bible is enough, before its interface starts.

**Lanes** (outline): one lane per module, because modules do not depend on each other (MOD-04), in three waves, of which the owner chose the first:
- **14-1**: Goals and Sprints (G-24), Focus Mode with typewriter scrolling (G-25), the rest of the Corkboard (G-27), Footnotes (built on 2026-12-27, mockup 35).
- **14-2**: Poetry and Chapter Notes Pages (their switches were built on 2026-12-27; on in libraries that exist), LitRPG Boxes and Vim Keys, Alignment and Other Fonts, Read Aloud and Look Up (all built on 2026-12-28).
- **14-3**: Pen Names and Bound Shelves (several authors, Duplicate of LIB-04, Reshelve and binding; built on 2026-12-28); Covers, imported and painted, with the network permission (built on 2026-12-28).

**Phase transition criteria**:
- [ ] MC-01 — The modules of waves 14-1 to 14-3 exist, each off by default in a new library, omittable and without dependency on another module.
- [ ] MC-02 — CI builds the core alone, each module alone, all modules and each declared profile (R-17).
- [ ] MC-04 — A test shows no network traffic unless painted covers are on and the author asks for a cover (PKG-05, SEC-01).
- [ ] MC-03 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md` for the mockups of this milestone, with the means of capture; each deviation is fixed or logged as a `CANON GAP`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 14
frs: [FR-32, FR-05]
nfrs: [NFR-04, NFR-05, NFR-07]
risks: [R-17]
scope: docs/specs/lp-20261226-m13-m15-clarification.md §5, §7
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01)
input_from_previous: "Milestone 13 deliverables"
mockups: [01, 04, 13, 15, 18, 19, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 57, 58, 59, 60, 61, 62, 64, 65, 66, 67, 68, 69, 70, 71, 72, 82, 84]
gaps: [G-24, G-25, G-27]
lanes: one per module, in waves 14-1, 14-2, 14-3
```

---

### Milestone 14S — Screenplay (outline)

**Target date**: none (D-10); after M14
**Status**: [x] implemented 2026-12-28, waiting for the owner check on real GNOME
**Effort**: L
**Spec phase**: Phase 14S
**FRs in scope**: FR-32 (SCR-01 to SCR-07, GOA-04, ROW-06, MOD-08, IMP-03), FR-05

**Description**: The Screenplay module, separated from M14 by the owner on 2026-12-26: its editor, cards, page layout, title page, counters, and Fountain, FDX and PDF files.

**Agreed scope**: `docs/specs/lp-20261226-m13-m15-clarification.md`, section 5. It is scope, not a design: no code starts from it.

**Mockups**: 77 to 81 and 83, approved by the owner on 2026-12-28.

**Phase transition criteria**:
- [x] MC-01 — An experiment on the round trip of Fountain, with the convention for Shot, is decided first.
- [x] MC-02 — SCR-01 to SCR-07, GOA-04, ROW-06 and IMP-03 pass their specification checks on synthetic fixtures, with Cards on, off and left out of the build (MOD-08).
- [x] MC-03 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 14S
frs: [FR-32, FR-05]
nfrs: [NFR-04, NFR-05, NFR-07]
risks: [R-17]
scope: docs/specs/lp-20261226-m13-m15-clarification.md §5
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01)
input_from_previous: "Milestone 14 deliverables"
mockups: [77, 78, 79, 80, 81, 83]
```

---

### Milestone 15 — Import, export, publication, languages (outline)

**Target date**: none (D-10); after M13, beside M14; 15-E closes after M14S
**Status**: [ ] in progress (lane 15-A)
**Effort**: L
**Spec phase**: Phase 15
**FRs in scope**: FR-33, FR-34

**Description**: Import and export reach the specification's full set, including NEO library import, and all baseline interface languages and dictionaries are delivered.

**Agreed scope**: `docs/specs/lp-20261226-m13-m15-clarification.md`, section 6. It is scope, not a design: no code starts from it.

**Mockups**: 08 (Export Chapter…; G-28); 48 to 54 (15-B), 55 and 56 (15-C), 73 to 76 (15-D), 62 and 63 (15-E), approved by the owner on 2026-12-28.

**Lanes** (outline):
- **15-A — NEO library** (first, as soon as M13 closes): built, see the checkpoint of 2026-12-27.
- **15-B — Manuscripts in**: DOCX, TXT and Markdown. The reading and the writing are built, see the checkpoint of 2026-12-27; Import Manuscript… is built, see that of 2026-12-28. Import Chapters…, with the module More Exports of 15-C, and the round trip with Word are built, see the last checkpoint of 2026-12-28.
- **15-C — Books out**: EPUB, DOCX, Export Chapter… (G-28), and the module More Exports.
- **15-D — Agents and printers** (after 15-C): Manuscript Format, Paperback for KDP, Email Draft to Myself. Built, see the last checkpoint of 2026-12-28.
- **15-E — Languages and dictionaries** (closes last): 17 interface languages, Italian and English reviewed, the others declared as machine-assisted. The choice of the language in Preferences is built, with Italian and English, see the checkpoint of 2026-12-28.

**Phase transition criteria**:
- [ ] MC-01 — IMP-01, IMP-02, IMP-04 and EXP-01 to EXP-08 pass their specification acceptance criteria on synthetic fixtures.
- [ ] MC-02 — All LNG-01 languages have complete catalogs and all LNG-04 dictionaries are bundled with audited licences.
- [ ] MC-04 — With M14 and M14S closed, all 15 OPT-01 modules exist.
- [ ] MC-03 — The mockup check of spec §5.4 is recorded in `DEVELOPMENT.md` for the mockups of this milestone, with the means of capture; each deviation is fixed or logged as a `CANON GAP`.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 15
frs: [FR-33, FR-34]
nfrs: [NFR-06, NFR-08, NFR-09]
risks: [R-09, R-10]
scope: docs/specs/lp-20261226-m13-m15-clarification.md §6, §7
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01); NEO is read-only
input_from_previous: "Milestone 13 deliverables"
mockups: [08, 48, 49, 50, 51, 52, 53, 54, 55, 56, 62, 63, 73, 74, 75, 76]
gaps: [G-28]
lanes: [15-A NEO library, 15-B manuscripts in, 15-C books out, 15-D agents and printers, 15-E languages and dictionaries]
```

---

### Milestone 16 — Stesura 1.0 (outline)

**Target date**: none (D-10); after M14S and M15
**Status**: [ ] not started
**Effort**: L
**Spec phase**: Phase 16
**FRs in scope**: FR-35

**Description**: Parity audit, hardening and the release pipeline deliver Stesura 1.0 against specification §19.3.

**Mockups**: all, as part of the parity audit.

**Phase transition criteria**:
- [ ] MC-01 — E2E-01 to E2E-20 pass and the NEO parity audit is recorded.
- [ ] MC-02 — PKG, SEC and CI requirements are green, branch protection is configured (R-18), and the owner authorises the release.
- [ ] MC-03 — A final mockup check of spec §5.4 covers every mockup; no gap of the gap map is open without a logged decision.

**SP generation brief**:
```yaml
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 16
frs: [FR-35]
nfrs: [NFR-07, NFR-08, NFR-09]
risks: [R-18]
constraints: all from spec §5 + plan §3; outline only until re-specified (D-01); release needs owner authorization
input_from_previous: "Milestones 14, 14S and 15 deliverables"
mockups: all
```

---

## 7. Definition of Done

- [ ] All milestone phase-transition criteria (M1 to M16, including M6A and M14S) are met with evidence recorded in `DEVELOPMENT.md` on the exact candidate commits.
- [ ] Both owner checks and the first user test are recorded, and all open questions from spec §8 are resolved or explicitly deferred with an ADR.
- [ ] Milestones 13 to 16 have been re-specified after the first user test and their revised briefs applied.
- [ ] Every gap of the mockup gap map (§6) is closed or has a logged decision, and the final mockup check of M16 is recorded.
- [ ] Specification, ADRs, `docs/IMPLEMENTATION.md` and command documentation reflect the delivered state.
- [ ] The owner has authorised the 1.0 release.

---

## 8. Plan Changes

<!-- Append-only log of deviations. Include SP-originated deviations that
     affect downstream milestones. -->

<!-- Format: - YYYY-MM-DD — source (SP-xxx / manual) — what changed — impact on plan -->

- 2026-12-22 — manual (owner) — ADR-15 approved in a revised text (Pandoc Markdown subset with bold, section markers, inline placeholders, one TOML-headed file per item) — the M4 code merged as 208dcf8 implements the first text and must be reworked, with MC-01 and MC-02 re-evidenced, before M4 closes and M5 starts.

- 2026-12-23 — owner statement — M3 experiments (a) chapter sheets on GtkTextView and (c) custom widget with IME/accessible text were both reported successful by the owner; the written verdict is not yet in DEVELOPMENT.md (the 2026-12-22 checkpoint still lists them PENDING). Markers M1 to M5 flipped to [x] by the orchestrator (M1, M2, M4, M5 merged in main; M3 per the owner statement) — impact: M6 keeps GtkTextView (D-05) unless the recorded verdict says otherwise

- 2026-12-24 — manual (owner) — The owner approved the mockup set (`design/mockups/`), asked for the gaps between the build at `0c66aed` and the mockups to be scheduled in the remaining or new milestones, for the work to be parallelised, and for a directive to check the interface against the mockups. Added Milestone 6A (shell hosts and mockup alignment), the mockup gap map G-01 to G-28, lanes and waves for M6A to M16, a mockup criterion in every interface milestone and `mockups`, `gaps` and `lanes` keys in the briefs — impact: seventeen milestones; M12 now also waits for M6A; the interface lanes of M7 to M11 wait for lane 6A-A; the first user-test bar (D-02) and spec non-goals are unchanged, so page kinds, Find and Replace, page profiles, onboarding and the bookshelf stay in M13 and goals, focus modes, MARGIN cards and covers in M14. FR-19 named four views in M6 and the build has the Manuscript view only: the others are completed by M6A, M7 and M8.

- 2026-12-26 — manual (owner) — Names of the structure views settled: Structure (Struttura) for the view, Outline (Scaletta) for the list, Corkboard (Bacheca) for the cards, Sketch (Traccia) for the note of a chapter as well as of a section. The sketch in grey on the page is in Milestone 8 — impact: lane 8-D has no open name left. The owner also asked for Milestones 8 to 11 to be implemented in parallel, and allowed each of their pull requests, and those of Milestone 12, to be merged once its checks pass.

- 2026-12-26 — manual (owner) — Fifteen questions on Milestones 13 to 15 and three contradictions between the documents answered by the owner; record and agreed scope in `docs/specs/lp-20261226-m13-m15-clarification.md` — impact: new Milestone 14S (Screenplay) between M14 and M16; the file format is frozen when M13 closes, with new criterion MC-04; generated covers move from M14 to M13, with mockups 18 and 19 redrawn and mockup 29 added, approved the same day; the NEO import is lane 15-A and starts when M13 closes; the module More Exports is delivered by M15; the network permission enters the package with painted covers in M14. MC-01 of M13 stays open: it needs the findings of the first user test. No implementation is authorised by this entry.

- 2026-12-28 — manual (owner) — The owner approved mockups 36 to 39 and 46 to 84 for the screens of Milestones 14, 14S and 15 that had none, and chose Wiktionary for Look Up (Q-08) — impact: no screen of these milestones waits for a mockup; section 6.10 of the design bible has their rules.
