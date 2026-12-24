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
