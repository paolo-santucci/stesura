# [LP-ASSESS] Stesura 1.0 (merged)

---

## Module: domain-core

# [LP-ASSESS] domain-core
(Saved by the orchestrator from the code-reviewer's reply, condensed.) Static reading; no tests run.
Paths: src/lib.rs, markdown.rs, manuscript.rs, editing_session.rs, editing_session/

## Findings
Small, GTK-free, explicit about invariants; a sound base for one history per book. A plain-prose engine that saves on every edit, not yet an editor backend.
Solid: scalar offsets, virtual separators never persisted (manuscript.rs:101-154); stale projections rejected (editing_session.rs:95-113); ProjectedGroup stages without I/O (projected_group.rs:49-78); shared 50-action history dropped with session (editing_session.rs:44-50,267-274); codec refuses what it cannot round-trip (markdown.rs:32-59).
Gaps:
1. Each commit is one action and one synchronous journaled save (editing_session.rs:182-190), cap 50; per-keystroke wiring gives ~50 keystrokes of Undo. Coalescing belongs in core (PORT-03).
2. No autosave boundary; history and durable write are inseparable (NFR-01 risk).
3. Plain strings only: no formatting, scene breaks, notes, Darlings (DAT-01).
4. Undo/Redo return bool (:214,230): no caret or affected chapters.
5. No change/revision contract for views; whole-book reprojection.
6. Chapter-boundary editing undefined (manuscript.rs:140-149; ui/projected_action.rs:1-3,137).
7. No composite text+structure action (editing_session.rs:15-21).
8. Commands are Metadata, Delete, Split, Merge; no append; merge refuses titled second chapter (journal.rs:230-234).
9. EditingSession<'a> borrows Library (:44-45), awkward for UI state.
10. English io::Error strings shown raw in UI; catalogs need typed errors.
11. No feature registry or library.toml (MOD-01..07).
Cost (inferred, unmeasured): decode/encode and verify of every chapter per edit plus fsyncs; up to 100 book copies in history.

## Affected files
All module files, src/storage*, src/ui*, Cargo.toml, application.yml, container/*.sh, flatpak/, AGENTS.md.

## Risks
High: building the editor on String prose then adding formatting/scenes reworks offsets, history, journal (freeze content model first). High: 50-keystroke Undo or fsync latency. High: undefined boundary behaviour. High: crate split falls outside CI path filters and lacks --workspace.
Medium: container scripts grep name = "stesura"; any structural error invalidates the session; one external change fails the whole book. Low: lock_book blocks without timeout.

## Tech debt
Unused TextHistory and StructuralHistory duplicate EditingSession; stringly errors; whole-book re-encode; interim replacement policy comment; missing Rustdoc; single-chapter Library::save/prose to retire.

## Suggested order and gates
Crate split with CI fix and duplicate removal; typed errors, catalogs, registry; content model and boundary rules; session (owned handle, coalescing, save/flush split, composite actions, change report); editor after sheet experiment.
Gates: core tests in CI without GTK; defined Undo groups, >=50 (STO-10); Undo returns caret; GTK-free boundary-key tests; latency and memory on 100k-word fixture.


---

## Module: storage

# [LP-ASSESS] storage
(Saved by the orchestrator from the code-reviewer's reply, condensed.) Static reading at 98056ac; no tests run.
Paths: src/storage.rs, src/storage/

## Findings
Sound base: stable IDs, checked paths, atomic writes, conflict detection, replayable journals with interruption tests. Models only ordered prose chapters; saving and history are synchronous and coupled.
Critical:
1. A journal conflict locks the book for good: pending intent blocks load (storage.rs:152-154; journal.rs:83), recovery refuses on conflict (journal.rs:147,585-630), no resolve API. Need resolution keeping both versions (STO-05).
2. Every recorded edit is a synchronous durable write (editing_session.rs:182-189): split "record in history" from a debounced off-thread "flush" before wiring the editor.
3. No scene model; codec escapes *, so an external *** fails to load (markdown.rs:17-25).
Important:
4. Manifest allows only novel/chapter (storage.rs:22-46,271-294); no notes, Darlings, outline, loose cards, author, Parts, library.toml. Generalise the journal (journal.rs:22-40) before adding sidecars; bump schema, no migration.
5. English io::Error strings; need typed StorageError.
6. Blocking lock without timeout (journal.rs:60-80); save cost grows with book; use a storage worker, try_lock, benchmark.
7. One invalid book hides the whole library (storage.rs:89-108).
8. Missing STO-03..07 (manifest backup, monitoring, conflict chapter, daily backup, snapshots); plan must say which gate the first user test.
Also: unused StructuralHistory; merge leaves unmarked files; merge refuses titled second chapter (journal.rs:230); history holds full manuscript clones.

## Affected files
storage.rs, storage/journal*.rs, metadata_change.rs, structural_history.rs (remove), editing_session*, manuscript.rs, markdown.rs, ui.rs.

## Risks
High: wiring editor before history/flush split; locked book after conflict; sidecars added one by one multiply crash states. Medium: EditingSession borrows Library; storage and manuscript import each other (move together). Low: external rename race.

## Tech debt order
Core crate split with typed errors; history/flush split and worker; document model and schema bump; generalised journal and conflict resolution; notes/Darlings/outline, backups, snapshots; remove StructuralHistory.


---

## Module: gtk-ui

# [LP-ASSESS] Stesura from current code to 1.0: GTK UI module

```yaml
# metadata
project: stesura
request_type: feature
assessed_modules: 1
```

**Date**: 2026-12-17
**Author**: code-reviewer
**Initiative**: "Plan Stesura from the current code to 1.0; detail up to the first user test"

---

## Module: gtk-ui

**Path**: `src/main.rs, src/ui.rs, src/ui/`
**Agent**: code-reviewer

Method: static reading only. No build, test, lint or smoke run was executed for this assessment. **[V]** = read in source or docs; **[I]** = inference, to be confirmed.

### Findings

**Current shape [V]**
- `main.rs:5-18` dispatches `run` or `--smoke`. `ui.rs` (631 lines) holds localisation (`:17-29`), one `Workspace` struct with shelf, recovery, editor, autosave and status widgets (`:31-47`, `:49-259`), style (`:261-271`), all widget construction and signal wiring (`:280-477`), app start (`:479-514`) and two smoke suites (`:516-631`).
- The editor is a plain `GtkTextView` (`ui.rs:337-347`) with native undo (`:336`), 800 ms debounce (`:203-220`), whole-buffer save through `Library::save` (`:222-245`), one chapter only (`storage.rs:166-172`, `:55-60`).
- No sheet, desk, chapter head, title editing, header view switcher, panes, preferences, spellcheck or export in the module. CSS is one rule, generic serif 18 px (`ui.rs:263`) with 44/36 px padding; the canon asks for page tokens, Gelasio 17 px, 72/70/90 px padding and a sheet on a desk (`docs/canon/ui-design-bible.md` §4, §6.4).
- `projected_action.rs:58-113` mirrors GTK user actions into a `ProjectedGroup`; it never vetoes or rewrites the buffer (`:1-2`). Only the smoke uses it.
- Sound and worth keeping [V]: weak references in signal closures, close blocked on failed save (`ui.rs:465-472`), recovery needs explicit confirmation and is smoke-tested with conflict retention (`:556-631`), accessible labels on entry and editor.

**Gap to the continuous multi-chapter editor [V unless marked]**
1. **Cross-chapter delete.** A native selection delete removes the virtual newline; the adapter then rejects the whole action as diverged (`projected_action.rs:137-145`, proven by the smoke `projected_group_smoke.rs:80-98`) and nothing restores the buffer. DOC-01 needs this to work. The editor must intercept delete/cut/paste/type-over/drag before GTK mutates, apply `Manuscript::replace` semantics (`manuscript.rs:127-154`, keeps separators, empties middle chapters) and re-render. Backspace at a chapter start needs a defined outcome (no-op or merge). This is the main design item.
2. **Persistence per action.** `commit_projected_group` writes synchronously before recording (`editing_session.rs:158-189`); each save re-reads every chapter file (`storage.rs:229-243`) and stages a journal (`storage/journal.rs:105-141`). Wired to GTK user actions, each keystroke means disk I/O and fsync on the main thread, two full projections per signal (`projected_action.rs:138-139`, `manuscript.rs:101-119`) [I: too slow at 150k words; measure]. STO-01 asks for non-blocking, debounced autosave.
3. **Undo granularity.** History is 50 entries, one per commit (`editing_session.rs:10`, `:267-274`). One entry per GTK user action gives about 50 keystrokes of Undo. A coalescing and staging policy (word/pause grouping, flush before structural commands, view change and close) is needed in the domain, not in GTK.
4. **Undo ownership.** Native undo must be off and Ctrl+Z / Ctrl+Shift+Z, context-menu and `text.undo` actions rerouted to the session; buffer re-render must restore caret, selection and scroll (only selection offsets exist, `projected_action.rs:35-48`). Re-render by full `set_text` would lose tags and scroll [I: apply minimal range updates].
5. **Ownership.** `EditingSession<'a>` borrows `Library` (`editing_session.rs:44-59`) while `Workspace` owns the `Library` (`ui.rs:31-32`): storing both is self-referential. Make the session own or share the library during the core split.
6. **Failure UX.** Any storage error poisons the session (`requires_reopen`, `editing_session.rs:254-265`); the current Retry button (`ui.rs:233-242`) cannot work. Needed: keep unsaved prose, reopen/recover, reconcile; external change currently just fails.
7. **Enter gestures** (DOC-02: scene, chapter) and chapter-title editing have no UI; the codec has no scene-break construct (`markdown.rs:7-31`), so the format change must precede the editor (no migration required).

**Sheets per chapter on GtkTextView**
- [V] Canon describes one "desk → sheet → chapter head" surface; the initiative wants space before each chapter and sheet edges drawn behind.
- [I] Space can be a per-chapter first-paragraph tag (`pixels-above-lines`), edges a `TextView` subclass overriding `snapshot_layer` below the text. Risks for the early experiment: tags need re-application after edits at boundaries; an empty chapter is an empty line, and the spike notes a trailing empty paragraph cannot take a tag (`spikes/native-pagination/README.md`, "validation scope"); GTK validates line heights lazily, so off-screen y positions may be approximate and edges may jump under scroll/resize; `pixels_below_lines(10)` (`ui.rs:344`) and the `Clamp`-around-scroller layout (`:353-362`) leave no desk inside the scroller.
- Titles must not be inserted into the buffer: offsets would diverge from the projection (`reconcile`). Draw them in the reserved space or overlay widgets [I]; either choice needs a keyboard and Orca path for heading roles (§6.4). This should be a pass/fail criterion of the experiment, alongside IME preedit, and it is a fallback trigger for the custom widget.

**Custom paginated widget (later)** [V]: the spike `Surface` is a `DrawingArea` with commit-only IME (`surface.rs:232-233`) and no accessible-text implementation found. IME preedit/surrounding text and Orca are new work, and the user-test bar requires them (`docs/IMPLEMENTATION.md`, "First user-test candidate"). [I] Schedule an early accessibility/IME feasibility check: `AccessibleText` binding support in gtk4 0.9 / runtime GTK is unverified.

**Architecture prerequisites**
- [I] Before adding features, split `ui.rs` by responsibility: application/composition, library shelf, recovery, editor view, save coordination, page style, smoke harness (AGENTS.md §2.2). Views should share one per-book session/buffer owner so single, facing and continuous share history (PAG-01).
- [V] Strings are inline pairs (`ui.rs:23-29`), no plurals (word count `:194-199`), two languages against LNG-01's list; PORT-06 forbids hard-coded strings. Domain errors are English `io::Error` text shown raw (`ui.rs:82,93,115,239`): catalogs need typed core errors mapped in the UI.
- [V] No feature registry, preferences store or action registry exists; accelerators are set ad hoc (`ui.rs:455-463`). OPT-01 (all features off by default) and OPT-05 shortcuts depend on them.
- [V] Ctrl/Alt: the only accelerator is Alt+Left; ADR-13 allows Alt only for HIG navigation, so keep or record it.

**Test coverage** [V]
- No `#[test]` in the module; coverage is `--smoke`: create, insert, save, reopen, recovery, projected adapter (4 scenarios).
- Untested: debounce timing, save failure and Retry, close-request veto, library list errors, keyboard input, IME, accessibility (bus unavailable in CI, DEVELOPMENT.md), Italian strings.
- [I] Gates for the editor milestone need real input-path smokes (`delete-from-cursor`, `cut-clipboard`, `paste` keybinding signals) rather than direct buffer calls, plus GTK-free tests for edit policy and coalescing, and a 150k-word latency measurement. The owner hands-on check on real GNOME remains necessary.

### Affected files

- `src/ui.rs` — decomposed; editor, save, strings, style all change
- `src/ui/projected_action.rs` — becomes the live input adapter, or is replaced by pre-mutation interception
- `src/ui/projected_group_smoke.rs` — extend with boundary deletion, paste, undo routing
- `src/main.rs` — catalog/locale initialisation
- `src/editing_session.rs`, `src/editing_session/projected_group.rs`, `src/manuscript.rs`, `src/storage.rs`, `src/storage/journal.rs` — outside this module, but ownership, coalescing and write cost gate the editor
- `tests/test_packaging.py:16-17` — reads `APP_ID` from `src/ui.rs`; breaks if the constant moves
- `tests/test_packaging.py` `test_staged_install`, `data/install.sh` — exact installed-file set; catalogs must be added to both
- `.github/workflows/application.yml` — path filter lists `src/**` only; a core crate elsewhere would not trigger CI
- `Cargo.toml`, `flatpak/prepare.sh` (not read) — workspace split and any new dependency must still vendor offline

### Risks

- High: cross-chapter editing on `GtkTextView` requires overriding native mutation paths (keys, clipboard, DnD, IME commit); a missed path diverges buffer and model and can lose typed text.
- High: synchronous per-action durable writes make typing latency scale with book size; undo depth collapses without coalescing.
- High: sheet/title drawing on `GtkTextView` may be unstable under lazy layout; fallback to a custom widget would pull the IME/accessibility work forward.
- High: paginated widget accessibility and IME are unproven and sit on the first-user-test bar.
- Medium: after the crate split, root `cargo test` may skip the core unless workspace/default members and CI commands are updated [I].
- Medium: session poisoning with no UI recovery path leaves unsaved prose only in the buffer.

### Tech debt

- `ui.rs` mixes all responsibilities; `build_window` is about 200 lines (`:280-477`); smoke code ships in the binary (`:516-631`, `ui.rs:12-13`).
- Inline bilingual `tr()` and raw English domain errors.
- `has_pending_save` errors are swallowed in the shelf list (`ui.rs:62-69`, `_` arm); the later open does report them.
- Library list is buttons in a `Box` rebuilt on each refresh (`ui.rs:50-84`); acceptable until the bookshelf milestone.
- `IMPLEMENTATION.md` "Current milestone" text is stale against the code; the new plan should supersede it.

### Suggested ordering and gates for the planner [I]

1. Foundations: core crate, catalogs, feature/action registry, `ui.rs` split. Gate: unchanged smoke behaviour, CI covers both crates.
2. Experiment: chapter sheets on `TextView` (scroll, resize, empty chapter, 150k words, titles, IME, Orca). Gate: written pass/fail and fallback decision.
3. Domain: owned session, staged commits with coalescing, debounced persistence, scene/title format. Gate: GTK-free tests and latency budget.
4. Continuous editor wired, native undo removed, failure/recovery UX. Gate: input-path smokes, owner GNOME check.
5. Paginated widget: IME/accessibility feasibility first, then views sharing the session. Gate: owner GNOME check.


---

## Module: pagination-spike

# [LP-ASSESS] pagination-spike
(Saved by the orchestrator from the code-reviewer's reply, condensed.) Static reading; verdict: approve with notes, reuse layout core, rewrite widget.
Path: spikes/native-pagination/

## Findings
Reusable: line_pages.rs:21-57 (packing), incremental.rs:31-88 (stable-suffix reflow), surface.rs:74-106 (shaping cache), :146-149,372-435 (viewport paint), :112-118 (char/byte mapping). 15 unit tests.
Continuous sheets: pixels-above-lines at paragraph start works (RESULTS.md:74-81), fails only mid-paragraph. Drawing sheets BEHIND text never tested (only opaque overlay, ui.rs:66-72,234-263); try TextView snapshot_layer. No scroll/resize test. Lazy line validation may move iter_location off screen. Do not copy width polling.
Widget gaps: no preedit/surrounding text (:232-233), no accessible text, single click only, no word movement/PageUp/preferred column, fixed 400x520 Serif 18, no styles/chapters/forced break/single page, native buffer undo.
Defects not to carry: expect panic on oversized line (:100-103); full recompute per change (:74-106,340-345); cache key is text only (:82-89); reuse compares only source and height (incremental.rs:37-42); soft-wrap End affinity (inferred).
Evidence limits: timings exclude frame latency and memory; 6/6 manual checks on older surface; Wayland, IME, Orca, Flatpak unverified.

## Affected files
line_pages.rs, incremental.rs (move to core/layout crate); surface.rs (reference, rewrite in modules); line_probe.rs:5-19 (Pango adapter, PORT-04); publication.rs, publication.typ (PDF seed: no chapters, fonts, cancel or timeout; needs typst in Flatpak); tools/keyboard_smoke.py.

## Risks
High: IME and accessible text unbuilt, required for first user test; GtkAccessibleText likely needs GTK 4.14 while crates target v4_8 (Cargo.toml:13). High: pointer/keyboard behaviour must be rebuilt; own milestone. Medium: two layout engines may disagree on wrapping; widget must route edits/Undo through the session; chapter rules absent from packing model; memory unmeasured.

## Tech debt
No committed Cargo.lock, unpinned toolchain, lax clippy/fmt in spike CI; superseded pagination.rs and tag experiment; surface.rs mixes concerns; stale README/VALIDATION.

## Suggested order
Sheet experiment; continuous editor fixing Undo/offset contracts; early IME+accessibility spike for widget; move layout core with break rules; build widget; owner check.


---

## Module: build-packaging-ci

# [LP-ASSESS] Stesura 1.0: build, packaging and CI

```yaml
project: stesura
request_type: feature
assessed_modules: 1
```

**Date**: 2026-12-17
**Author**: code-reviewer
**Initiative**: "Plan Stesura from the current code to 1.0"

---

## Module: build-packaging-ci

**Path**: `Cargo.toml, rust-toolchain.toml, data/, flatpak/, tests/, .github/workflows/`
**Agent**: code-reviewer

Tags: **[V]** read or observed at HEAD 98056ac; **[I]** inferred, not executed. No builds or tests were run.

### Findings

**Current state**
- [V] One package with a default `gui` feature (`Cargo.toml:1-19`); Rust pinned to 1.100.1 (`rust-toolchain.toml:2`); no workspace.
- [V] The latest main-push application, Flatpak, spike and container runs for 98056ac succeeded (`gh run list`).
- [V] Application CI runs contract tests, domain and native tests, smoke, Clippy and fmt (`application.yml:44-64`). Flatpak CI runs on every PR, builds offline, smokes and uploads a bundle (`flatpak.yml:4,30-47`). Sandbox permissions are Wayland, fallback-X11 and IPC only (`flatpak/...Stesura.json:10-14`).

**Crate split (foundation)**
- [V] Both application workflow path filters list `src/**` but no member-crate directory (`application.yml:6-24`). [I] After a move to e.g. `crates/core/`, core-only PRs would skip the application gates silently.
- [V] The image seed copies only root `Cargo.toml`/`Cargo.lock` and stubs `src/{lib,main}.rs` (`container/Containerfile:113-116`); `.dockerignore` admits no member manifests; `container.yml:33-50` watches root manifests only. [I] The image build fails once members exist.
- [V] Bootstrap and smoke detect the checkout by `^name = "stesura"$` in the root manifest (`container/bootstrap.sh:29-30`, `smoke-test.sh:32-33`). [I] A virtual workspace breaks both.
- [V] CI and smoke commands pass no `--workspace` (`application.yml:56-62`, `smoke-test.sh:117-123`). [I] With a root package plus members, core tests and Clippy would silently not run.
- [V] `test_packaging.py:16` reads `APP_ID` from `src/ui.rs`; `AGENTS.md` section 5 and `CLAUDE.md` document single-crate commands.
- [V] PORT-01 (`SPECIFICATION.md:521`) also requires CI to compile the core for `aarch64-linux-android`; neither the workflows nor `rust-toolchain.toml` provides that target.

**Translation catalogs**
- [V] Strings are compiled-in en/it pairs through `tr()` (`src/ui.rs:17-29`, about 39 call sites). No `po/` or `.mo` installation exists. LNG-01 requires Gettext, 17 languages and plurals (`SPECIFICATION.md:282`); PORT-06 requires catalogs not tied to GTK (`:526`).
- [V] `data/install.sh:10-15` installs five files and `test_packaging.py:41-49` asserts that exact set. Desktop and metainfo translations are inline `it` entries.
- [V] `msgfmt` exists in the GNOME 50 SDK but not on this environment's PATH. [I] The dev image, application CI and local setup need `gettext`; `install.sh` needs a `.mo` step; a new `po/` must join the CI path filters.

**Feature registry**
- [I] No packaging impact if it is plain Rust in the core. A GSettings schema or new data file would change `install.sh`, its test and the path filters. Persisted feature state should not depend on GSettings (PORT-02, `:522`).

**Spellcheck (first user test)**
- [V] GNOME Platform 50 as installed here ships enchant-2, hunspell and dictionaries including `it_IT` and `en_US`; no `libspelling` library appears in its lib directory, and the dev environment has no `libspelling-1.pc`.
- [I] Libspelling would need a new Flatpak module. PORT-06 prefers a Rust Hunspell-compatible checker, which could read the runtime dictionaries without new permissions. Full LNG-04 coverage is not verified (several locale variants and licences unchecked). CI needs an Italian dictionary package for tests.

**PDF export (first user test)**
- [V] The manifest has no Typst module (`flatpak/...json:24-58`). The spike spawns a `typst` process (`spikes/native-pagination/src/publication.rs:10`). Typst 0.13.1 is downloaded without checksum in the spike CI (`native-pagination-spike.yml:53-58`) and with checksum in the image (`container/Containerfile:35-36,69-75`).
- [I] The biggest packaging unknown: choose bundled binary (sha256-pinned source per architecture), source build, or library; then vendor offline, bundle OFL/GUST fonts (bible line 77), audit licences (SEC-02) and add a sandbox export smoke. The current `--smoke` would not detect a missing `typst`.

**Fidelity of the test build**
- [V] Flatpak builds and installs the **debug** binary (`flatpak/...json:31-32`), and `test_flatpak.py:27` enforces it. [I] A user test of long-manuscript editing on a debug build would give misleading performance.
- [V] CI apt targets Ubuntu 24.04 (this environment has GTK 4.14.5, libadwaita 1.5.0) while the Flatpak uses GNOME 50. [I] Any API newer than 4.14/1.5 breaks application CI and the dev image; either cap features or move native CI into the GNOME 50 SDK.
- [V] The manifest copies the tree and calls the SDK extension's `cargo` (`json:29-32`). [I] The `rust-toolchain.toml` pin is not honoured in Flatpak (no rustup), against CI-01 version coherence.

**Test and gate coverage**
- [V] The first-user-test bar requires a real GTK keyboard smoke and an audit (`IMPLEMENTATION.md:25`). Application CI has neither; keyboard E2E exists only in the spike (`native-pagination-spike.yml:45-46`). No `cargo audit`/`deny` or coverage step exists (CI-04, CI-06).
- [V] Actions use mutable tags in the application, Flatpak and spike workflows (`application.yml:38`, `flatpak.yml:17,42`), while `container.yml:105-107` requires SHAs. Dependabot covers only the submodule, not Cargo or Actions.
- [V] Branch protection could not be read (HTTP 403); the rulesets list is empty. [I] CI-07 is probably unmet; path-filtered workflows cannot be required checks without an always-reporting job.
- [I] Xvfb cannot prove sheet drawing under real Wayland scroll/resize; the owner hands-on checks need an installable bundle. The upload exists; install steps and the isolated-library note (`IMPLEMENTATION.md:21,26`) do not yet exist in these files.

### Affected files

- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` - workspace, new dependencies, Android target.
- `.github/workflows/application.yml` - path filters, `--workspace`, Android check, audit, keyboard smoke.
- `.github/workflows/flatpak.yml`, `native-pagination-spike.yml` - export smoke, pins; spike retirement once promoted.
- `flatpak/io.github.paolo_santucci.Stesura.json`, `flatpak/prepare.sh` - Typst, fonts, spelling, release profile.
- `data/install.sh`, desktop, metainfo - catalogs, fonts, translated metadata.
- `tests/test_packaging.py`, `tests/test_flatpak.py` - hard-coded paths, file set and debug target.
- Outside the module but coupled: `container/Containerfile`, `container/{bootstrap,smoke-test}.sh`, `.dockerignore`, `container.yml`, `AGENTS.md`, `CLAUDE.md`.

### Risks

- **High**: the crate split silently narrows CI (path filters, missing `--workspace`) while staying green.
- **High**: Typst in an offline Flatpak (size, architecture, fonts, licences) is unproven and blocks the first user test.
- **High**: the crate split breaks the development image and bootstrap detection unless changed in the same PR.
- **Medium**: debug-profile bundle distorts the user test; GTK/libadwaita skew between CI and runtime.
- **Medium**: spelling library choice affects Flatpak modules, core portability and CI dependencies.
- **Medium**: missing audit and keyboard smoke leave the stated user-test bar unmeetable.

### Tech debt

- Unpinned Actions; narrow Dependabot; unverified Typst download in the spike workflow.
- Flatpak toolchain not tied to the Rust pin; bundle built in debug.
- `test_packaging.py` couples packaging to a UI source file.
- No audit, licence, coverage or branch-protection gate; spike uses floating `stable` without `--locked`.

### Suggested ordering and acceptance gates (planning input)

1. **Workspace split**, one PR: update filters, commands (`--workspace`), image seed, detection greps and tests. Gate: the PR's application, Flatpak and container runs are green, the logged core test count does not drop, and a core-only change triggers application CI.
2. **Catalogs**, after the split: gate is no hard-coded UI strings, `.mo` installed in the sandbox, and an Italian-locale smoke.
3. **Early packaging experiment**, parallel to the editor experiment: Typst plus one spell check inside the offline Flatpak. Gate: sandbox smoke exports a PDF with embedded fonts and flags a misspelled Italian word.
4. **Before the first owner hands-on check**: release-profile bundle, install and isolation instructions.
5. **Before the first user test**: keyboard smoke, audit, licence inventory. Later (outline only): SemVer tag release pipeline (CI-08/09), more architectures, remaining catalogs and dictionaries.


---

## Spec Inputs

### Owner decisions from the interview (binding)
Plan Stesura from the current code to 1.0 (docs/SPECIFICATION.md v0.5, docs/canon/ui-design-bible.md, docs/canon/product-vision.md; implemented state in DEVELOPMENT.md). Detail up to the first user test; only outline the optional feature modules, import/export and release after it. First user test keeps the bar in docs/IMPLEMENTATION.md (single and facing pages, Outline Cards, Italian spellcheck, basic PDF export). Foundations first: split the GTK-free core into its own crate, add translation catalogs and the feature registry. Continuous editor built on GtkTextView over the multi-chapter edit session; each chapter on its own sheet (space before its first paragraph, sheet edges drawn behind), editing, selection and scrolling uninterrupted across chapters; an early experiment validates the drawing under scroll and resize, falling back to a custom widget. Custom paginated widget (from spikes/native-pagination) comes later for single and facing pages. One Undo history per book, shared by all views, discarded on close. On-disk format may change without migration (no real writing exists). Short owner hands-on checks on real GNOME after the continuous editor and after the page views. No dates; milestones ordered by dependency and risk with acceptance gates.

### Affected areas
src/ui.rs and src/ui/ (decompose; editor, autosave, strings, style); src/editing_session*, src/manuscript.rs, src/markdown.rs, src/storage* (move to a GTK-free core crate together); spikes/native-pagination line_pages.rs and incremental.rs (reuse), surface.rs (rewrite); Cargo.toml, CI workflows, container/, flatpak/, data/install.sh, tests/*.py.

### Key risks
1. Cross-chapter delete/cut/paste on GtkTextView: the current adapter only detects divergence; mutations must be intercepted or reconciled.
2. Every edit is a synchronous fsynced write and one of 50 Undo entries: need in-memory history with coalescing, debounced off-thread flush, per-chapter deltas.
3. No content model for scenes, formatting, notes, Darlings; freeze the model and offset semantics before the editor; generalise the journal before adding sidecars.
4. Chapter sheets drawn behind GtkTextView are untested (spacing tag works); empty/trailing paragraph, lazy line heights, chapter titles outside the buffer, IME and Orca are pass/fail criteria with a fallback to a custom widget.
5. Custom widget has no IME preedit, accessible text or full pointer/keyboard behaviour; accessible-text API may need GTK 4.14 (floor is v4_8). Spike early.
6. Typst inside an offline Flatpak (and spellcheck library/dictionaries) unproven; early packaging experiment.
7. Crate split can silently narrow CI and break the container image and bootstrap detection; change them in the same PR.
8. A journal recovery conflict leaves a book unopenable; a storage error poisons the session and can strand unsaved prose.

### Tech debt first
Remove unused TextHistory and StructuralHistory; typed core errors before catalogs; own the Library handle in EditingSession; split ui.rs; release-profile Flatpak for user tests; keyboard smoke and audit in CI (required by the first-user-test bar).

### Scope boundaries
Detailed: foundations, document model, continuous editor, shell, core writing tools, pages/PDF, first user test. Outline only: 15 feature modules (beyond what the test needs), import/export, all languages, release.
