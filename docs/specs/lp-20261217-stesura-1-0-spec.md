# [LP-SPEC] Stesura: from the current code to 1.0

```yaml
# metadata
project: stesura
version: 1.0.0
supersedes: null
context-priority: high
```

**Date**: 2026-12-17
**Author**: lp-spec-writer
**Revised**: 2026-12-26 (scope of phases 13 to 15 and new phase 14S; see §10)
**Status**: draft
**Plan ref**: `docs/plans/lp-20261217-stesura-1-0-plan.md`

**Binding baseline.** `docs/SPECIFICATION.md` v0.6 remains the product baseline. This document references its requirement IDs and does not restate, reduce or replace them. It adds scope boundaries, sequencing, global constraints and acceptance gates. Where the two disagree, the specification wins, except for the owner decisions listed in §1.1, which must be written back into the specification or an ADR before the phase that depends on them closes.

**Related inputs:** `docs/canon/product-vision.md`, `docs/canon/ui-design-bible.md`, `design/mockups/` (index in its `README.md`), `docs/IMPLEMENTATION.md`, `DEVELOPMENT.md`, and the assessment at `docs/specs/lp-20261217-stesura-1-0-assessment/lp-20261217-stesura-1-0-assessment.md` (static reading at commit 98056ac; its statements marked inferred are unverified).

---

## 1. Context & Problem

### 1.1 Current state

- **Domain.** One Cargo package with a default `gui` feature. A GTK-free library holds a narrow reversible plain-prose Markdown codec, journaled multi-file storage with conflict detection, a continuous manuscript projection over all chapters (Unicode scalar offsets, virtual chapter separators) and an editing session with one 50-action history for text and structure.
- **GUI.** A single-chapter `GtkTextView` with native undo and an 800 ms autosave. It does not use the editing session or the manuscript projection, and it refuses books with more than one chapter. `ui.rs` holds nearly all UI responsibilities. UI strings are inline English/Italian pairs.
- **Pagination.** A separate spike (`spikes/native-pagination/`) has a reusable layout core (line packing, incremental reflow) and a disposable drawing widget without IME preedit or accessible text.
- **Delivery.** Application, Flatpak, spike and container workflows succeeded at 98056ac. The Flatpak builds a debug binary. UAT gates passed: 0 of 6.
- **Specification gaps.** No scene breaks, formatting, notes, placeholders, Darlings, Outline, Parts, `library.toml`, feature registry, translation catalogs, spellcheck or export.

**Owner decisions (binding input to this document):**

| ID | Decision |
|----|----------|
| D-01 | Plan to 1.0; detail up to the first user test; only outline the optional feature modules, import/export and release after it. |
| D-02 | The first user test keeps the bar in `docs/IMPLEMENTATION.md` ("First user-test candidate"). |
| D-03 | Foundations first: GTK-free core in its own crate, translation catalogs, feature registry. |
| D-04 | The continuous editor is built on `GtkTextView` over the multi-chapter editing session. Each chapter sits on its own sheet (space before its first paragraph, sheet edges drawn behind the text); editing, selection and scrolling are uninterrupted across chapters. |
| D-05 | An early experiment validates the sheet drawing under scroll and resize; if it fails, the continuous view falls back to a custom widget. |
| D-06 | The custom paginated widget (from the spike) comes later, for single and facing pages. |
| D-07 | One Undo history per book, shared by all views, discarded on close. This answers specification question Q-03. |
| D-08 | The on-disk format may change without migration, because no real writing exists. |
| D-09 | Short owner hands-on checks on real GNOME after the continuous editor and after the page views. |
| D-10 | No dates. Milestones are ordered by dependency and risk, each with acceptance gates. |
| D-11 | (2026-12-24) The mockup set in `design/mockups/` is the visual reference of the interface. Every interface phase is checked against it (§5.4). What the build lacks against the mockups is scheduled in the remaining phases, or in new ones, so that work can proceed in parallel. |
| D-12 | (2026-12-24) The BOOK pane lists editorial pages, parts and chapters only; section cards sit at the top of MARGIN; other page kinds are added from a split button "New Chapter" whose menu holds the ten other kinds, and the app chooses the place; the chapter row menu has a "Page Kind…" item; the corner status drops the book total when the desk margin is narrow; labels use header capitalisation (bible §6.2, §6.3). |

### 1.2 Problem statement

The domain layer is a sound but narrow base, the live application cannot edit a multi-chapter book, and there is no ordered path from here to a usable author test and then to 1.0. The decisive risks (cross-chapter editing on `GtkTextView`, write cost and Undo depth per keystroke, sheet drawing, IME and accessibility in a custom widget, offline PDF and spelling in Flatpak) are unproven and would cause large rework if discovered late.

### 1.3 Opportunity

A first user test lets the owner write in Stesura and judge the north star (vision NS: the author never loses their place) before the large breadth of 1.0 is built. Settling the content model, the core boundary and the feature registry first keeps the later 15 modules (vision B2), other-platform portability (B1, D5) and NEO outcome parity (B3) affordable.

---

## 2. Goals & Non-Goals

### Goals

1. Deliver a first user-test candidate that meets every item of the `docs/IMPLEMENTATION.md` bar, installable as a Flatpak with an isolated test library.
2. Put all domain, storage, session and layout logic in a GTK-free core crate with translation catalogs and a feature registry before feature work starts.
3. Make the whole book one continuous editable space with a single per-book Undo history (vision NS, P1; DOC-01).
4. Lose no word in any tested failure: crash, interrupted write, external change (vision P2, D1).
5. Retire each high risk in §7 through a gated experiment or test before the work that depends on it.
6. Keep an ordered outline from the first user test to 1.0 in which every mandatory requirement of the specification has a phase (specification §19.3).

### Non-Goals

1. No dates, estimates or velocity targets (D-10).
2. No detailed design, in this document or in the first plan, for the phases after the first user test (D-01).
3. Not before the first user test: screenplay, LitRPG, poetry creation commands beyond what the test bar needs, footnote creation, goals and sprints, focus mode, typewriter, Vim, read aloud, pen names, bound shelves, covers, anthologies, KDP, manuscript format, email draft.
4. Not before the first user test: import of any format, including NEO libraries (IMP-04), and export other than basic PDF.
5. Not before the first user test: languages and dictionaries beyond Italian and English, the full bookshelf, onboarding, snapshots, daily backups, Find and Replace.
6. No migration of data written by current builds (D-08). No persistent Undo across restarts (D-07).
7. No change to the vision's non-goals: no third-party plugins (NG1), no sync or account (NG2), no AI that writes (NG3), no lists, tables, links or images in the manuscript (NG4), no telemetry (NG5), no academic features (NG6), no paid tier (NG7).
8. No Android or macOS interface; only the core boundary that keeps one possible.
9. No stable release, merge to main or Flathub publication without explicit owner authorization.

---

## 3. Functional Requirements

"First test" means the first user-test candidate. Parenthesised IDs are specification requirements; a requirement listed as partial is completed in a later phase.

### 3.1 Foundations

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | Domain, document, storage, editing session and layout logic live in a core crate with no GTK, GIO, GLib or Flatpak dependency, tested alone in CI and compiled for `aarch64-linux-android` (PORT-01, PORT-04). | Must |
| FR-02 | Core failures are typed values that the interface turns into translated messages; no raw internal error text reaches the author. | Must |
| FR-03 | Every user-visible string, including desktop and AppStream metadata, comes from Gettext catalogs with plural support, complete in Italian and English (PORT-06; LNG-01 partial; LNG-02 partial). | Must |
| FR-04 | A core feature registry defines each optional feature with stable ID, label, description, default off and platforms, persists state in `library.toml`, and hides a disabled feature's actions, shortcuts and panes without hiding content (MOD-01, MOD-02, MOD-05; OPT-03). | Must |
| FR-05 | Each feature delivered as a module is also a Cargo feature that a build can omit, with no dependency between features (MOD-03, MOD-04, MOD-06, MOD-07). | Must |

### 3.2 Document model and data safety

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-06 | A typed document model with stable IDs represents chapters, titles, scenes, inline emphasis, underline, strike, poetry and flush paragraphs, placeholders and anchors, notes and Darlings, and round-trips losslessly to the on-disk format (DAT-01, DAT-02, DAT-03, DAT-04, DAT-06; EDT-01, EDT-03 as data). | Must |
| FR-07 | Content the model does not support is preserved byte for byte or the change is refused with an explicit message; it is never silently dropped (specification §14.2; MOD-05). | Must |
| FR-08 | Every multi-file operation, including those on notes, outline and Darlings files, is recoverable after interruption at any step (STO-02, STO-03). | Must |
| FR-09 | An external change or a recovery conflict keeps both versions and leaves the book openable (STO-04, STO-05). | Must |
| FR-10 | One invalid or damaged book does not prevent the library from listing and opening the other books. | Must |
| FR-11 | Autosave is debounced, runs off the GTK main thread, writes only changed files and flushes on view change, focus loss and close; its timing lives in the shared application layer (STO-01; PORT-03; NAT-08). | Must |
| FR-12 | After a save failure the unsaved prose stays visible and in memory, a persistent banner explains the failure, and the author has a working path to save it (UX-08; bible §6.8). | Must |
| FR-13 | One history per open book covers text and structural changes from all views, holds at least 50 grouped actions, restores caret and affected place on Undo and Redo, and is discarded on close (D-07; STO-10; DOC-07). | Must |

### 3.3 Continuous editor and shell

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-14 | All chapters of a book appear in one scrollable editing surface in which typing, selection, cut, copy, paste, drag and drop and deletion work across chapter boundaries without losing text or diverging from the model (DOC-01, DOC-07). | Must |
| FR-15 | Each chapter is shown on its own sheet on the desk, with the chapter head in the space before its first paragraph, and the drawing stays correct during scroll, resize, zoom and editing (D-04; bible §6.4). | Must |
| FR-16 | Enter once, twice and three times create a paragraph, a scene break and a new chapter, without reacting to IME input (DOC-02). | Must |
| FR-17 | Chapters can be titled, inserted, reordered, split, merged and deleted recoverably, with titles separate from body text and offsets (DOC-03, DOC-05, DOC-08; TIT-01, TIT-03, TIT-05, TIT-06; TIT-02 for manuscript and Outline). | Must |
| FR-18 | The author can apply the core inline formats and flush and poetry paragraphs, and the manuscript shows book typography from the first character (EDT-01, EDT-03; specification §1.2 "Immediate typography"; EDT-04 partial). | Must |
| FR-19 | The project window provides the Manuscript, Notes, Outline and Darlings views, the BOOK and MARGIN panes, corner status and keyboard navigation, and returns caret, selection and scroll after any excursion (UX-01, UX-02, UX-03, UX-04, UX-14, UX-16, UX-17; NAT-04). | Must |
| FR-20 | The periphery dims while the author types (UX-15). | Should |
| FR-21 | The library lets the author create and open books in an isolated test library (UX-11; IMPLEMENTATION "First user-test candidate"). | Must |
| FR-36 | The project window hosts what later phases add without a change to its own files: a view stack whose switcher appears with the second view, MARGIN sections in the bible's order, a grouped chapter row menu and main menu, and a Preferences window with a Features page that lists only the modules that exist. No host shows a control for a feature that does not exist (UX-13, UX-14; OPT-01 partial; OQ-09; §5.3). | Must |
| FR-37 | The shell follows the decisions of 2026-12-24 that need no new data: labels in header capitalisation, Rename in the chapter row menu, and the short corner status when the desk margin is narrow (D-12; bible §6.2, §6.3). | Must |
| FR-38 | Every screen and state delivered by a phase is compared with its mockup and the result is recorded, as §5.4 prescribes (D-11). | Must |

### 3.4 Writing tools, pages and export

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-22 | The author can write book and chapter notes and insert, find and resolve placeholders (NOT-01, NOT-02). | Must |
| FR-23 | The author can send a selection to Darlings and restore it, and deleted structural items with text are kept there (NOT-04, NOT-05). | Must |
| FR-24 | Outline List shows chapters and sections consistent with the manuscript, with creation, navigation and reordering (OUT-01, OUT-02, OUT-03, OUT-04). | Must |
| FR-25 | The Cards module shows one row group per chapter, with reordering by pointer and keyboard as one Undo step (OUT-05; ROW-01, ROW-02, ROW-03, ROW-04, ROW-05). | Must |
| FR-26 | Italian spellcheck runs on demand, is off at every launch, offers suggestions and personal words, and works offline in the Flatpak (LNG-03, LNG-05 and LNG-06 partial; LNG-04 for Italian and English). | Must |
| FR-27 | The Page views module shows single and facing editable pages that share document, selection, caret and history with the continuous view (PAG-01, PAG-02, PAG-03; EDT-06 partial). | Must |
| FR-28 | The page views support IME preedit and surrounding text, accessible text for Orca, and keyboard and pointer navigation including word, line, page and grapheme movement (PAG-02; UX-09; KEY-05). | Must |
| FR-29 | The author can preview a basic narrative book and export it to PDF offline, with preview and PDF sharing one composition, cancellable and without overwriting silently (PAG-04, PAG-05; EXP-01 PDF only; EXP-08). | Must |
| FR-30 | Every action delivered in a phase is reachable and usable by keyboard alone, with an automated test and a place in the shortcuts window (KEY-01, KEY-02, KEY-03, KEY-04, KEY-06, KEY-08; OPT-05). | Must |

### 3.5 After the first user test (outline only)

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-31 | The remaining core is completed: library and onboarding, snapshots, backups, Find and Replace, editorial pages and Parts added from the BOOK pane split button with the Page Kind… item (D-12), the page profiles, generated covers, preferences, and the freeze of the file format with migration after a backup (LIB-01 to LIB-04, LIB-06, COV-01, DOC-05, EDT-02, EDT-04, EDT-06, NOT-06, PKG-04, STO-04, DAT-05, STO-06 to STO-09, STO-11, STO-12, FIND-01, DOC-04, UX-05, UX-06, UX-07, UX-10, OPT-02, OPT-04). | Must |
| FR-32 | The remaining optional features are delivered as modules until all 15 of OPT-01 exist (OUT-06, OUT-07, OUT-09, ROW-06, NOT-03, EDT, GOA, SCR, IMP-03, LIB-05, BND, COV-02 to COV-04, LNG-07). Screenplay is phase 14S; the module More Exports is delivered by phase 15. | Must |
| FR-33 | All baseline interface languages and dictionaries are delivered (LNG-01, LNG-02, LNG-04, LNG-05, LNG-06). | Must |
| FR-34 | Import and export reach the specification's full set, including NEO library import (IMP-01, IMP-02, IMP-04, EXP-01 to EXP-08, TIT-04; Fountain and FDX, IMP-03 and SCR-06, are in phase 14S). | Must |
| FR-35 | The 1.0 release meets the definition of done, parity audit and release pipeline (specification §19.3; PKG-01 to PKG-07; SEC-01, SEC-02; CI-01 to CI-10; E2E-01 to E2E-20). | Must |

Priority key: **Must** blocks the milestone that maps to the requirement. **Should** is included if it does not block the milestone's gate. **Could** is deferred unless trivial to add.

---

## 4. Non-Functional Requirements

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Performance | Typing stays responsive on a long book (specification NFR-01, PAG-03). | [ASSUMED] p95 input-to-render below 50 ms on a synthetic 150,000-word, 100-chapter fixture; no disk I/O on the GTK main thread while typing; hardware and results recorded. |
| NFR-02 | Scalability | Open, scroll, resize, zoom and reorder remain usable on large books (specification NFR-02). | Measured on a 200,000-word, 100-chapter, 500-card fixture before the first test; memory recorded, including Undo history. Budgets fixed from the first measurements. |
| NFR-03 | Reliability | No word is lost (vision P2, D1; specification NFR-03). | Zero losses in fault-injection, conflict, round-trip and boundary-editing tests; simulated crashes recover all flushed text; the unflushed window is bounded by the debounce and periodic flush. |
| NFR-04 | Accessibility | Keyboard, screen reader, contrast and scaling (specification NFR-04; vision D2). | Keyboard-only tests cover every delivered action; Orca, high contrast and 200 % scaling checked on real GNOME in the owner checks and first test, results recorded. |
| NFR-05 | Flow | No modal interruption while writing; reference tasks stay within limits (NAT-01, NAT-04, NAT-05, NAT-09). | Delivered BEN-01 to BEN-18 tasks stay within their maximum steps in keyboard tests. |
| NFR-06 | Localization | Italian and English are first-class. | No untranslated or hardcoded user string; smoke run in an Italian locale. |
| NFR-07 | Maintainability | TDD, module ownership and complexity rules of `AGENTS.md` section 2. | All `AGENTS.md` section 5 gates green on the exact candidate commit; the core test count does not drop across the crate split. |
| NFR-08 | Security and licensing | Offline core, minimal permissions, audited dependencies (SEC-01, SEC-02; CI-06). | Flatpak permissions unchanged unless justified; dependency audit and licence inventory (crates, Typst, fonts, dictionaries) pass before the first test. |
| NFR-09 | Reproducibility | The test build is built offline from pinned, checksummed sources (PKG-01). | Clean offline Flatpak build and sandbox smoke, including a PDF export and a spell check; release profile used for owner checks and the first test. |

---

## 5. Architectural Constraints

### 5.1 Stack & patterns

- Rust with the pinned toolchain and committed `Cargo.lock`; GTK 4 and Libadwaita; GTK/Pango editing, Rust pagination, GTK/GSK drawing, Typst for preview and PDF (ADR-03, ADR-05). No Electron, WebView or HTML layout engine.
- Cargo workspace: a GTK-free core crate and a separate application crate. Interface modules depend on the core, never the reverse (PORT-01 to PORT-07).
- Feature modules depend only on the core and its contracts; the application composition layer connects them (MOD-04, MOD-07). No runtime code loading (MOD-09).
- Markdown and TOML are canonical; no second canonical format and no database. Core positions are Unicode scalar offsets; chapter separators are never persisted.
- There is one authoritative in-memory book state and history per open book. Views do not keep their own document copy or Undo stack; native `GtkTextView` undo is disabled where the session owns history.
- Chapter titles are not part of the text buffer's editable content. [ASSUMED] They are drawn or overlaid in the reserved space with a keyboard and screen-reader path.
- The continuous view uses `GtkTextView`; replacing it with a custom widget is allowed only on a recorded fail of the sheet experiment (D-05). The fallback keeps every requirement, including IME, Orca and keyboard operation.
- [ASSUMED] The supported GTK and Libadwaita floor is that of the GNOME 50 Flatpak runtime, and native CI and the development image provide the same. This replaces the current `v4_8` feature floor and the older Ubuntu 24.04 libraries (GTK 4.14, Libadwaita 1.5) on which the design bible's CSS variables and shortcuts dialog are expected to be unavailable (inferred, verify in phase 1).
- All UI implementation within this LP — components, screens, states, motion, layout, design tokens — must comply with `docs/canon/ui-design-bible.md`. Deviations require a `<!-- CANON GAP: ... -->` flag at SP-spec time and an explicit decision logged in `docs/decisions/`.
- The mockups in `design/mockups/` are the visual reference for composition; §5.4 states how they are used and checked (D-11).
- Product trade-offs follow the vision's order D1 to D6 (data safety, accessibility, flow, HIG, portable core, NEO familiarity).

### 5.2 Integration boundaries

| System | Direction | Contract / Notes |
|--------|-----------|------------------|
| Local filesystem (test library) | inbound / outbound | Behind a core file-access interface (PORT-02): validated paths, atomic durable writes, locks, conflict detection. |
| External writers and sync tools | inbound | Treated as untrusted; both versions are kept on conflict (STO-04, STO-05). |
| Typst | outbound | Pinned, checksummed, bundled in the Flatpak; receives a derived intermediate source; never invoked per keystroke. Library or controlled process is decided by the phase 3 experiment. |
| Spelling dictionaries | inbound | Read offline from the runtime or the bundle; licences audited. |
| GNOME portals, clipboard, IME, AT-SPI (Orca) | inbound / outbound | Platform services stay outside the core (PORT-07). |
| GitHub Actions and Flatpak builder | outbound | Gates per `AGENTS.md` section 5; path filters must cover every crate and catalog directory. |
| `paolo-santucci/neo` | inbound | Read-only parity baseline at the pinned commit. |
| Common development container submodule | inbound | `container/common/` is never edited here. |

### 5.3 Hard constraints

- Data safety first: no operation is exposed in the UI until its interruption, conflict and Undo behaviour is tested.
- No fake or unsupported control is enabled without disclosure (`docs/IMPLEMENTATION.md`).
- Offline for all core work; no telemetry, account or Stesura sync; no new filesystem or network permission without an approved requirement.
- Test builds keep their library isolated; automated tests use synthetic data only.
- Workspace changes update CI path filters, `--workspace` commands, container image seed, bootstrap and smoke detection, contract tests and the command documentation in the same pull request.
- A workflow that did not run, was skipped or cancelled is not a passed gate. Manual GNOME, Orca and Wayland checks are recorded only when performed.
- GPL-3.0-only, application ID `io.github.paolosantucci.Stesura` and provisional icon status are preserved.
- Work happens on short-lived branches with draft pull requests into main; merge and publication need owner authorization.

### 5.4 Mockup conformance (D-11)

The mockups are listed, with their requirements and phases, in `design/mockups/README.md`.

1. **Precedence.** `docs/SPECIFICATION.md` decides behaviour, the design bible decides tokens, components and rules, and the mockups decide composition: the regions and their order, the controls and their kind, labels and capitalisation, menu items with their grouping and order, pane sections, and the states shown. The mockups are HTML renders, so pixel equality, font rasterisation and the sample text are not criteria.
2. **At SP-spec time.** The SP-spec lists the mockups of its phase (plan, `mockups:` key of the milestone brief). Every element visible in them is in scope, or assigned to a later phase by the plan's gap map, or raised as a `CANON GAP`.
3. **Before an interface lane closes.** The implementer captures each delivered screen from a real run of the candidate build, at the mockup's window size and in the mockup's state, and compares the two against the list of point 1. The means of capture is stated (the smoke run under Xvfb, or a real GNOME session).
4. **Outcome.** Each mockup gets one result in the `DEVELOPMENT.md` checkpoint: matches; deviation fixed; `CANON GAP` with its decision; or not delivered yet, with the phase that delivers it. A comparison that was not made is recorded as not made; it is never a pass.
5. **Later-phase elements.** An element that a mockup shows and a later phase delivers is absent from the build until then. It is never present and disabled, and never faked (§5.3).
6. **Changing a mockup.** The mockups change only with the owner's approval, in the same pull request as the design bible when a rule changes.
7. **Owner checks.** Owner checks 1 and 2 and the first user test include a side-by-side look at the mockups of the delivered screens.
8. **Screens without a mockup.** Where `design/mockups/README.md` lists none, the phase follows the design bible alone and records "no mockup", unless the owner approves one first.

---

## 6. High-Level Roadmap

No dates (D-10), so a dependency graph replaces the template's Gantt chart. Phases 1 to 12 are the detailed scope; phases 13 to 16 are outline only and are re-specified after the first user test.

```mermaid
flowchart TD
    P1[1 Core crate] --> P2[2 Catalogs, registry, UI split]
    P1 --> P3[3 Risk experiments]
    P1 --> P4[4 Document model and storage]
    P4 --> P5[5 Editing session]
    P2 --> P6[6 Continuous editor]
    P3 --> P6
    P5 --> P6
    P6 --> C1{{Owner check 1}}
    C1 --> P6A[6A Shell hosts and mockup alignment]
    P6A --> P7
    P6A --> P8
    P6A --> P9
    P6A --> P10
    P6A --> P11
    C1 --> P7[7 Notes and Darlings]
    C1 --> P8[8 Outline and Cards]
    C1 --> P9[9 Italian spelling]
    C1 --> P10[10 Page views]
    P7 --> P8
    P4 --> P11[11 PDF]
    P3 --> P11
    C1 --> P11
    P10 --> C2{{Owner check 2}}
    P8 --> P12[12 First user test]
    P9 --> P12
    C2 --> P12
    P11 --> P12
    P12 --> P13[13 Core completion]
    P13 --> P14[14 Feature modules]
    P13 --> P15[15 Import, export, languages]
    P14 --> P14S[14S Screenplay]
    P14S --> P16[16 Release 1.0]
    P15 --> P16
```

| Phase | Description | Key deliverable | FRs included | Depends on |
|-------|-------------|-----------------|--------------|------------|
| 1 | Workspace split, typed core errors, removal of the duplicate histories, session that owns its library handle, CI and container updates, GTK floor | Core crate with intact gates | FR-01, FR-02 | — |
| 2 | Translation catalogs, feature and action registry, split of `ui.rs` by responsibility, keyboard smoke and audit in CI | Translatable, modular shell with unchanged behaviour | FR-03, FR-04, FR-05, FR-30 | Phase 1 |
| 3 | Three experiments: (a) chapter sheets on `GtkTextView`; (b) Typst and Italian spell check inside the offline Flatpak; (c) IME and accessible-text feasibility for a custom widget | Written pass/fail decisions | FR-15, FR-26, FR-28, FR-29 (feasibility only) | Phase 1 |
| 4 | Content model and on-disk format freeze, generalised journal, conflict resolution, library resilience | Versioned format with lossless round-trip | FR-06, FR-07, FR-08, FR-09, FR-10 | Phase 1 |
| 5 | History separated from persistence, grouping, off-thread flush, composite actions, change reporting, chapter-boundary rules | GTK-free editing session ready for views | FR-11, FR-13 | Phase 4 |
| 6 | Continuous multi-chapter editor with sheets, project window, titles, Enter gestures, formatting, failure UX, test library | Release-profile bundle and owner check 1 | FR-12, FR-14, FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-30 | Phases 2, 3, 5 |
| 6A | Shell hosts for later views, pane sections, menus and feature settings; label, row menu and corner status alignment; mockup check of the screens already built | Shell that later phases extend without editing the same files | FR-36, FR-37, FR-38, FR-30 | Phase 6 |
| 7 | Notes, placeholders, Darlings and their views and pane contents | Recoverable writing tools | FR-22, FR-23, FR-30, FR-38 | Phase 6; interface lanes also 6A |
| 8 | Outline List and Cards module | Structure views sharing the session | FR-24, FR-25, FR-05, FR-30, FR-38 | Phases 6, 6A, 7 |
| 9 | Italian spellcheck | On-demand spelling in the Flatpak | FR-26, FR-30, FR-38 | Phase 6; interface lane also 6A |
| 10 | Layout core promoted from the spike; new paginated widget; Page views module | Single and facing pages, owner check 2 | FR-27, FR-28, FR-05, FR-30, FR-38 | Phases 3, 6; integration lane also 6A |
| 11 | Basic narrative preview and PDF export | Offline PDF in the sandbox | FR-29, FR-30, FR-38 | Phases 3, 4, 6; interface lane also 6A |
| 12 | User-test readiness: full gates, audit, licence inventory, install steps, acceptance checklist, known limitations | First user-test candidate | FR-01 to FR-30, FR-36 to FR-38 (verification) | Phases 6A, 7 to 11 and owner check 2 |
| 13 | Core completion (scope agreed, not specified) | Complete always-on core; a real book can live in it | FR-31, FR-38 | Phase 12 |
| 14 | Feature modules for prose (scope agreed, not specified) | The modules of OPT-01 except Screenplay and More Exports | FR-32, FR-05, FR-38 | Phase 13 |
| 14S | Screenplay module (scope agreed, not specified) | Screenplays from the first line to PDF, Fountain and FDX | FR-32 (SCR, GOA-04, ROW-06, IMP-03), FR-05, FR-38 | Phase 14 |
| 15 | Import, export, publication, languages (scope agreed, not specified) | Full interchange and localization; the NEO import first | FR-33, FR-34, FR-05, FR-38 | Phase 13; last lanes also 14 and 14S |
| 16 | Parity audit, hardening, release pipeline (outline) | Stesura 1.0 | FR-35, FR-38 | Phases 14, 14S, 15 |

### 6.1 Acceptance gates

Every phase also passes the `AGENTS.md` section 5 gates on the exact candidate commit and records evidence and gaps in `DEVELOPMENT.md`. Every phase that delivers interface also records the mockup check of §5.4 for the mockups §6.2 assigns to it.

| Phase | Gate (all pass/fail) |
|-------|----------------------|
| 1 | Application, Flatpak and container runs green; core test count not lower; a core-only change triggers application CI; Android target check passes; existing smoke unchanged. |
| 2 | No hardcoded UI string; `.mo` catalogs installed in the sandbox; Italian-locale smoke passes; feature state persists in `library.toml`; a build without any optional feature compiles and tests; keyboard smoke and audit run in CI. |
| 3 | (a) Sheets stay aligned with text under scroll, resize, zoom and edits at boundaries, including an empty and a trailing chapter, on the 150,000-word fixture, with titles outside the buffer, working IME preedit and a path for Orca; otherwise the fallback is recorded. (b) A sandbox smoke exports a PDF with embedded fonts and flags a misspelled Italian word offline. (c) Preedit, surrounding text and accessible text demonstrated on the chosen GTK floor, or an alternative approved by ADR. |
| 4 | Property and golden round-trip tests for every modelled element; unsupported content preserved or refused; fault injection at every journal step; conflict and damaged-book tests leave the library usable; format recorded in an ADR. |
| 5 | GTK-free tests for grouping, 50 or more actions, Undo and Redo returning caret, flush without blocking the history, composite text and structure actions, and every boundary-key case; latency and memory measured. |
| 6 | Input-path smokes (keys, cut, paste, drag, delete, Undo) keep buffer and model equal across chapter boundaries; NFR-01 measured; save-failure test keeps prose; **owner check 1** on real GNOME Wayland (writing, cross-chapter selection, scroll and resize, IME, Orca, keyboard only) with no open data-loss defect. |
| 6A | With no optional module compiled, no switcher, section, menu entry or Preferences entry is shown for a feature that does not exist; a test-only view, pane section, menu entry and module each appear through their host without a change to the host's file; labels, Rename and the short corner status match the bible; the mockup check of the screens already built is recorded. |
| 7 | Placeholder follows moved text and never exports; Darlings restore after structural change and restart; interrupted operations recover. |
| 8 | ROW-01 to ROW-05 checks with 1, 2, 4 and 8 columns; each pointer action has a keyboard equivalent; Cards off and omitted loses nothing. |
| 9 | Offline Flatpak test with Italian fixtures (accents, elisions, personal words); no underline before the author asks. |
| 10 | Selection, caret, IME, Undo and keyboard navigation across pages and chapters; incremental layout equals full layout; NFR-01 measured; **owner check 2** on real GNOME Wayland including Orca. |
| 11 | Fixture PDF has expected pages, embedded fonts and selectable text; preview matches PDF; cancel works; no silent overwrite. |
| 12 | Every item of the `docs/IMPLEMENTATION.md` candidate bar is evidenced; delivered BEN limits met; install and isolation steps and manual checklist written; no known critical defect. |
| 13 to 16 | Defined when re-specified; the 1.0 bar is specification §19.3 with E2E-01 to E2E-20. |

### 6.2 Mockup scope and parallel lanes

A lane is a part of a phase that one contributor can build and test on its own branch, with its own modules. The plan names the lanes and their order; the SP-plan of each phase confirms the file ownership before work starts. Core lanes (GTK-free) of phases 7 to 11 start at owner check 1, together with phase 6A; interface lanes start when the phase 6A hosts are merged, so that no two lanes edit the same shell file.

| Phase | Mockups checked (`design/mockups/`) | What the phase adds against them |
|-------|--------------------------------------|----------------------------------|
| 6A | 01, 02, 03, 09, 12, 21, 23 to 28 | Hosts (view stack, MARGIN sections, grouped menus, Preferences with Features); header capitalisation; Rename in the row menu (08); short corner status; first recorded check of every screen already built |
| 7 | 01, 08, 11, 14, 17 | Notes view; chapter note under each BOOK row; placeholder popover; MARGIN sections Placeholders and Darlings from this chapter (the notes page link was removed by the owner on 2026-12-26); Darlings view; Move to Darlings in the row menu; view switcher becomes visible |
| 8 | 01, 15, 16 | Outline as list and as cards; section cards in MARGIN with the Cards module on; Outline in the view switcher |
| 9 | none | Spelling underline and suggestions menu, by the design bible |
| 10 | none (22 for the page settings it needs) | Single and facing page views, by the design bible |
| 11 | none | Preview and export, by the design bible; Export entry in the main menu (12) |
| 12 | all delivered | One recorded check of every delivered screen on the candidate |
| 13 | 04, 05, 06, 07, 08, 10, 18, 19, 20, 21, 22 | Page kinds and Parts with the split button, its menu, app-chosen placement and Page Kind…; Find and Replace; Night and Light profiles and drop cap; complete Preferences; onboarding; bookshelf with generated covers (18 and 19 redrawn and approved first) |
| 14 | 01, 04, 13, 15, 18, 19 | Goals and the "today" count in the corner status; focus modes; loose cards; imported and painted covers |
| 14S | none | A mockup, or the owner's word that the bible is enough, comes before its interface |
| 15 | 08 | Export Chapter… in the row menu |
| 16 | all | Final check of every mockup as part of the parity audit |

---

## 7. Risks & Mitigations

| ID | Risk | Likelihood | Impact | Mitigation |
|----|------|-----------|--------|------------|
| R-01 | Native cross-chapter delete, cut, paste, drag or IME commit removes a chapter separator; the current adapter only detects the divergence and a missed path can lose typed text. | High | High | Intercept or reconcile every mutation path before divergence; boundary rules in the core first; input-path smokes (phase 6 gate). |
| R-02 | Each recorded edit is a synchronous fsynced whole-book-verified write: typing latency grows with book size. | High | High | Separate history from persistence, debounced off-thread flush, per-chapter deltas; benchmark in phases 5 and 6. |
| R-03 | One history entry per GTK user action gives about 50 keystrokes of Undo. | High | High | Grouping policy in the core with GTK-free tests (PORT-03). |
| R-04 | Building the editor on plain strings and adding formatting, scenes and anchors later reworks offsets, history and journal. | High | High | Freeze model and offset semantics in phase 4, before the editor. |
| R-05 | Sheet drawing behind `GtkTextView` is untested: lazy line validation may make edges jump; empty or trailing paragraphs cannot take a spacing tag. | Medium | High | Experiment 3a with explicit pass/fail; custom-widget fallback, which pulls phase 10 IME and accessibility work forward. |
| R-06 | The custom widget has no IME preedit, accessible text or full pointer and keyboard behaviour, all on the first-test bar; the needed accessible-text API may require a newer GTK. | High | High | Experiment 3c early; raised GTK floor; widget is rewritten in modules, not promoted from the spike. |
| R-07 | The crate split silently narrows CI (path filters, missing `--workspace`) while staying green. | High | High | Same-pull-request updates and the core test-count gate (phase 1). |
| R-08 | The crate split breaks the development image and bootstrap checkout detection. | High | Medium | Update container files in the same pull request; container run is a phase 1 gate. |
| R-09 | Typst in an offline Flatpak (integration mode, size, architecture, fonts, licences) is unproven and blocks the first test. | High | High | Experiment 3b with checksummed sources; sandbox export smoke; licence inventory. |
| R-10 | Spelling library choice affects Flatpak modules, core portability and CI dependencies; dictionary licences unchecked. | Medium | Medium | Experiment 3b; prefer a Rust Hunspell-compatible checker; audit licences. |
| R-11 | A journal recovery conflict leaves a book permanently unopenable. | Medium | High | Resolution that keeps both versions (phase 4). |
| R-12 | A storage error poisons the session, strands unsaved prose, and Retry cannot work; external change just fails. | Medium | High | Reopen and reconcile path that keeps the in-memory prose (phases 5 and 6). |
| R-13 | Sidecar files added one by one multiply crash states. | Medium | High | Generalise the journal before adding the first sidecar. |
| R-14 | A debug-profile bundle, or CI libraries that differ from the runtime, distorts the owner checks and test. | Medium | Medium | Release-profile bundle before owner check 1; one library floor. |
| R-15 | Two layout engines (`GtkTextView` and Pagination) wrap differently and views feel inconsistent. | Medium | Medium | Shared typography values; views share positions, not page geometry; observed in owner check 2. |
| R-16 | Canon elements may not be achievable on `GtkTextView` (drop caps, sheet geometry inside the scroller, hyphenation). | Medium | Medium | Include in experiment 3a; record each shortfall as a canon gap with a decision. |
| R-17 | A large test matrix from modules that are off by default and omittable lets combinations rot (vision B2). | Medium | Medium | CI builds core alone, each feature alone, all features and each declared profile (MOD-03). |
| R-18 | Missing keyboard smoke, audit and branch protection leave the first-test and CI-07 bars unmet. | Medium | Medium | Add smoke and audit in phase 2; record the branch-protection limit and resolve before release. |
| R-19 | A sandbox-only test library hides portal behaviour needed by LIB-06 and PKG-04. | Medium | Medium | Keep file access behind an interface; validate portals early in phase 13 (SP-03). |
| R-20 | The detailed scope before the first test is large, so author feedback arrives late. | Medium | Medium | Owner checks 1 and 2; phases 7 to 11 are independent enough to be planned as small milestones. |
| R-21 | The mockups are HTML renders: treating them as pixel targets wastes work, and ignoring them lets the build drift from the approved composition. | Medium | Medium | §5.4: composition only, explicit precedence, one recorded result per mockup, changes only with owner approval. |
| R-22 | Lanes that run in parallel edit the same shell files (project window, BOOK and MARGIN panes, menus, shortcut table, catalogs) and collide or overwrite each other. | High | Medium | Phase 6A builds the hosts first; each lane owns its modules and registers through a host; the shortcut table and the catalogs are the only shared files, merged one lane at a time. |
| R-23 | A mockup shows elements of a later phase, and a contributor builds them early or leaves a disabled control. | Medium | Medium | The gap map assigns every element to one phase; §5.4 point 5 and §5.3 forbid fake controls; the 6A gate tests the empty hosts. |

---

## 8. Open Questions

All items are defensible defaults chosen without asking; the owner reviews them at the spec gate.

- [ ] **OQ-01** — [ASSUMED] Backspace at the start of a chapter, or Delete at its end, merges an untitled chapter into the previous one as one Undo step. With a titled chapter it does nothing, so no title is lost, until Darlings can hold it.
- [ ] **OQ-02** — [ASSUMED] Deleting or typing over a selection that spans chapters removes the selected text and keeps the chapter boundaries and titles, matching current domain behaviour; emptied chapters remain.
- [ ] **OQ-03** — [ASSUMED] Undo groups typing by word, pause (about 1 s), paragraph, paste or deletion, and closes the group before structural commands, view changes and close.
- [ ] **OQ-04** — [ASSUMED] Autosave keeps the specification's reference timing (800 ms debounce, about 20 s periodic flush).
- [ ] **OQ-05** — [ASSUMED] NFR-01's 50 ms p95 target applies to the whole 150,000-word book, not only a 10,000-word chapter; the reference hardware is the owner's machine.
- [ ] **OQ-06** — [ASSUMED] The first test requires STO-01 to STO-05 and STO-10. Snapshots and daily backups (STO-06 to STO-09) and Find and Replace come after, although the vision lists them as core.
- [ ] **OQ-07** — [ASSUMED] "Core notes and Darlings" means NOT-01, NOT-02, NOT-04 and NOT-05. Footnote creation and the history side of NOT-06 come later.
- [ ] **OQ-08** — [ASSUMED] "Core formatting" means EDT-01 and EDT-03 plus default book typography. Smart typography (EDT-02), alignment (EDT-05) and font choices come later; drop caps are optional for the first test and recorded as a canon gap if absent.
- [ ] **OQ-09** — [ASSUMED] Cards and Page views are delivered as real modules, off by default, enabled from a minimal Features page that lists only modules that exist. The full list of 15 (OPT-01) appears as modules arrive.
- [ ] **OQ-10** — [ASSUMED] The first test uses an isolated library inside the application's data. The portal-chosen visible folder (LIB-06) and onboarding (LIB-01) come in phase 13.
- [x] **OQ-11** — One window and one open book at a time in 1.0 (owner, 2026-12-26).
- [ ] **OQ-12** — [ASSUMED] The GTK and Libadwaita floor moves to the GNOME 50 runtime level, including native CI and the development image.
- [ ] **OQ-13** — [ASSUMED] The first test targets x86_64 only; aarch64 is validated before release.
- [ ] **OQ-14** — [ASSUMED] Spelling uses a Rust Hunspell-compatible checker in the core and Typst runs as a controlled, cancellable process, unless experiment 3b shows otherwise.
- [x] **OQ-15** — "Print/PDF preview" means an in-app preview of the Typst output and PDF export. There is no direct printing (owner, 2026-12-26).
- [ ] **OQ-16** — [ASSUMED] The owner is the first user tester.
- [ ] **OQ-17** — [ASSUMED] The paginated widget keeps the approved sharing of editing content with the continuous view (ADR-03); if the session model makes a shared `GtkTextBuffer` unsuitable, a new ADR needs owner approval.
- [ ] **OQ-18** — The canon rule logs deviations in `docs/decisions/`, which does not exist; the project records ADRs in `DEVELOPMENT.md`. [ASSUMED] The directory is created at the first deviation and linked from `DEVELOPMENT.md`.
- [ ] **OQ-19** — The Markdown dialect and sidecar layout (ADR-02, ADR-04) are frozen in phase 4 and need owner approval. Footnote, LitRPG and screenplay syntax must be preservable then, even if created later (MOD-05).
- [ ] **OQ-20** — Specification Q-01 (word counting) affects the corner status in phase 6. [ASSUMED] Words are Unicode word segments of body text, excluding titles and notes; The owner decided on 2026-12-26 that an elision is one word; the build still counts two, and phase 13 changes it before goals are stored. Hyphenated words, numbers and LitRPG boxes stay open.
- [ ] **OQ-21** — Specification Q-06, Q-09, Q-10, Q-13, Q-14 and the parts of Q-01, Q-02, Q-05, Q-08 and Q-11 not answered on 2026-12-26 remain open and are decided no later than the phase that needs them. Q-11 (bundled fonts) is needed in phase 6, Q-09 (logs) before phase 12.

---

## 9. Glossary

| Term | Definition |
|------|------------|
| 1.0 | The first stable release, with all mandatory requirements of the specification. |
| Accessible text | The interface through which a screen reader reads text, caret and selection. |
| ADR | Architecture Decision Record. |
| AT-SPI / Orca | The Linux accessibility interface and the GNOME screen reader. |
| BEN | Reference task with a maximum number of steps (specification §1.0). |
| BOOK / MARGIN | Left structure pane and right pane with the current chapter's marginalia. |
| Canon gap | A recorded case where the design bible does not cover, or cannot be met by, an implementation. |
| Cards / Outline List | The two representations of the outline; Cards is an optional module, List is always present. |
| Catalog | A Gettext translation file (`.po` source, `.mo` compiled). |
| CI / CD | Continuous Integration / Continuous Delivery. |
| Composition layer | Application code that orchestrates modules and connects them. |
| Core | The GTK-free crate with domain, storage, session and layout logic. |
| Darlings | Recoverable archive of text cut from the manuscript. |
| Desk / sheet | The area around the page, and the page surface on which text is written. |
| E2E | End-to-end acceptance scenario (specification §18.1). |
| Editing session | The per-book state that applies edits and owns the Undo history. |
| Host | A shell element that later phases extend by registering a view, pane section, menu entry or settings page, without editing the host's file. |
| Feature module / registry | An independent optional feature, and the core list of all such features and their state. |
| First user test | The candidate defined in `docs/IMPLEMENTATION.md`; not a release. |
| Flatpak / portal | The application packaging format, and the sandbox's mediated access to system services. |
| FR / NFR / OQ | Functional requirement, non-functional requirement and open question of this document. Specification IDs such as NFR-01 are qualified as "specification NFR-01". |
| HIG | GNOME Human Interface Guidelines. |
| IME / preedit / surrounding text | Input method; its uncommitted composing text; the context it reads around the caret. |
| Journal / intent | The durable record that lets a multi-file write be replayed after interruption. |
| Lane | A part of a phase that can be built and tested on its own branch in parallel with other lanes (§6.2). |
| LP / SP-spec, SP-plan | This long-cycle specification and its plan; the per-phase specification and plan derived from it. |
| Mockup / gap map | An approved render of a screen in `design/mockups/`; the plan's table that assigns each difference between the build and the mockups to a milestone and lane. |
| Module IDs (LIB, DOC, TIT, EDT, OUT, ROW, NOT, LNG, FIND, GOA, SCR, BND, COV, IMP, EXP, UX, NAT, KEY, OPT, MOD, DAT, STO, PAG, PORT, PKG, SEC, CI) | Requirement families of the specification. |
| NEO / parity | The reference application at its pinned commit; parity means the same outcomes, not the same behaviour. |
| Owner / owner check | The project owner; a short hands-on session by the owner on real GNOME. |
| Page views | Optional single and facing page views for novels. |
| Paginated widget | The custom GTK widget that draws and edits pages. |
| Placeholder | A note anchored to a text position, not exported. |
| Projection / virtual separator | The continuous text view of all chapters, and the newline between chapters that exists only in that view. |
| Spike / experiment (SP-01 to SP-08) | Time-bounded technical validation in specification §19.1; not production code. These SP numbers are unrelated to SP-specs. |
| TDD | Test-driven development. |
| TOML / Markdown / UUID / PDF | Metadata format, manuscript text format, unique identifier, and export document format. |
| Typst | The typesetting engine for publication preview and PDF. |
| UAT | User acceptance testing. |

---

## 10. Spec Impact (conditional)

Revision of 2026-12-24, requested by the owner after the mockup set and the comparison of the build at `0c66aed` with it.

| Change | Sections | Effect on phases |
|--------|----------|------------------|
| Mockups become the visual reference, with a recorded check per interface phase | D-11, FR-38, §5.1, §5.4, §6.1, R-21, R-23 | Every interface phase gains the check; phase 12 and phase 16 run it on everything delivered |
| BOOK pane, MARGIN cards, split button, Page Kind…, short corner status and label capitalisation recorded | D-12, FR-31, FR-37 | The parts that need no new data move to phase 6A; page kinds stay in phase 13 (DOC-04), section cards in MARGIN in phase 8 (OUT-08; moved from phase 14 by the owner on 2026-12-26) |
| New phase 6A, shell hosts and mockup alignment | FR-36, FR-37, §6, §6.1 | Runs right after owner check 1; the interface lanes of phases 7 to 11 depend on it; their core lanes do not |
| Parallel lanes | §6.2, R-22, glossary | Phases are split into lanes in the plan; no requirement is added or removed |

The first user-test bar (D-02) and the non-goals of §2 are unchanged: nothing listed there as "not before the first user test" moves earlier. FR-19 named the Notes, Outline and Darlings views in phase 6; the build delivers the Manuscript view only, because a control for a view that does not exist is forbidden (§5.3). The view stack is completed by phase 6A (host), phase 7 (Notes, Darlings) and phase 8 (Outline).

Revision of 2026-12-26, from the owner's answers on phases 13 to 15. The answers, the agreed scope of each lane and the open technical points are in `docs/specs/lp-20261226-m13-m15-clarification.md`.

| Change | Sections | Effect on phases |
|--------|----------|------------------|
| Screenplay becomes phase 14S | FR-32, FR-34, §6 | After phase 14 and before 16; takes IMP-03 and SCR-06 |
| The file format is frozen at the end of phase 13 | FR-31 | Syntax for footnotes, alignment, LitRPG boxes and page kinds is fixed before the freeze, even where the feature comes later |
| Generated covers move from phase 14 to 13 | FR-31, FR-32, §6.2 | Come with the bookshelf; mockups 18 and 19 are redrawn first |
| The NEO import opens phase 15 | FR-34 | Starts when phase 13 closes, beside phase 14 |
| The module More Exports is delivered by phase 15 | FR-32, FR-34 | "All 15 modules exist" is checked when phases 14, 14S and 15 are closed |
| Painted covers in the standard package | FR-32 | The network permission enters the manifest with that module in phase 14, and not before |

D-01 is unchanged: no lane has a detailed design, and phase 13 is specified after the findings of the first user test.
