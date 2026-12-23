# Spikes and canon assessment for M6 (continuous editor)

Scope: `spikes/chapter-sheets`, `spikes/native-pagination`, `docs/canon/ui-design-bible.md` §4, §6.4, §6.8, and the M3 checkpoints in `DEVELOPMENT.md`. The review is static, on worktree `/home/stesura-m6` at 22d4aa8. I ran nothing: no build, no tests, no CI. Every spike result below is quoted from `VERDICT.md` or `DEVELOPMENT.md`, not observed by me.

**Summary.** S1 is a sound proof that a `GtkTextView` can carry a chapter-sheet layer. Its geometry module, the below-text drawing and the paste fix are worth lifting. The spike is also a closed world. It has a static chapter list, three parallel index-keyed structures, a private `Manuscript` mirror, no Undo and no session. Its two per-frame tick callbacks contradict the verdict's own AT-SPI warning. M6 should treat S1 as evidence plus a small set of ideas, not as code to promote.

## Critical (must be designed away before the spec is final)

**C1. Permanent tick callbacks keep the frame clock running.**
- Where: `spikes/chapter-sheets/src/view.rs:123-128` (`sync_column`) and `titles.rs:49-54` (`position`). Both return `ControlFlow::Continue` forever.
- Why it matters: `add_tick_callback` makes GTK update the frame clock on every frame. The verdict's Consequences section says a permanently busy frame clock may keep the view from ever registering with AT-SPI. It says this was observed only under `GDK_DEBUG=no-vsync` on Xvfb, and CI removed no-vsync for the readback. So the spike's own A-ORCA-ATSPI pass does not prove the production behaviour.
- Note: the spike's own comment asks to check that the sheet drawing does not redraw continuously. It checked redraws, not ticks, so this was never tested.
- Fix for the spec: no permanent tick callbacks. Drive layout from events instead:
  - `notify::width` / `size-allocate` for margins;
  - `vadjustment::value-changed` and buffer `changed` for the sheet rectangles and the title positions;
  - `queue_draw` only when a rectangle actually changes.
- Add an acceptance check that the AT-SPI tree appears with the Orca-like, vsync-on run.

**C2. Three parallel chapter registries keyed by index.**
- Where: `view.rs:74` (`starts` marks), `boundary_guard.rs:48` (`Shared.starts`, a weak copy) and `titles.rs:16` (`labels`).
- Why it matters: production has merge, split, delete, restore and reorder (`StructuralRequest`, `ChangeReport.structure_changed`). The guard rejects every edit once `starts.len()` differs from the mirror (`start_offsets`, `boundary_guard.rs:87`). Nothing can re-sync it. Title labels are fixed at `attach`. The geometry is only proven for a static list.
- Fix: one registry owned by the view, keyed by chapter `Uuid`: mark, title label, cached rectangle. Rebuild or patch it from `ChangeReport` (plus a full re-read when `structure_changed`). The guard and the title overlays take it by shared reference.

**C3. The spike has no model-to-buffer replay path, so Undo and Redo are unproven on the view.**
- Where: `view.rs:102` (`set_enable_undo(false)`), `HistoryStep` in `change_report.rs:39`.
- Why it matters: the spike never replays a history step into the buffer. `ChapterChange` carries `chapter`, `old` range and `new_len` only, with no replacement text. Ranges are "in the coordinates left by the previous entry" and the report is applied in order. The view must therefore re-read the replacement text from `session.manuscript()` and apply the entries sequentially under the `applying` flag, then restore the caret and scroll to `Place`.
- Fix for the spec: define one function, `apply_report(buffer, registry, session)`, used for programmatic edits, Undo/Redo, boundary joins and reload. Specify its coordinate arithmetic with unit tests that need no GTK. The spike's `applying` flag, checked before any `RefCell` borrow, is the pattern to keep. A session behind `Rc<RefCell<..>>` will panic on re-entry otherwise.

## Important

**I1. The guard's mirror `Manuscript` must go.**
- The guard clones a private `Manuscript` and edits it with `replace` (`boundary_guard.rs:117-120`, `:158-186`). In production `EditingSession` is the only truth. Its `replace(TextEdit{start,end,text,source})` returns `EditOutcome::{Applied{caret,report}, Unchanged, BoundaryKey}`.
- The spike's "reject in `insert-text`/`delete-range`, then apply per-chapter deletions" shape is reusable. Its mirror update becomes `session.replace(..)`.
- The spike classifies every edit by position only. Production must also set `EditSource::{Typing, Paste}`. That is what `paste_clipboard` is for.
- A cross-chapter delete is now decided by the session, which returns the report. The guard's clone-and-compare step (`:157-167`) disappears.

**I2. Boundary key handling is not spiked.**
- The spike rejects a delete of exactly one separator and counts it. The session now returns `BoundaryKey` and offers `join_at_boundary` -> `Joined(HistoryStep)` or `Refused(TitledChapter | MarkedSection)`.
- The join restructures chapters (marks, overlay removal, headings) from inside a GTK `delete-range` emission. Specify that it runs from an idle callback after the emission, or that the view stops the emission and then calls the join. The Refused outcome needs a canon pattern: bible §6.8 has the reversible-result toast, but no wording or pattern for a refused merge.

**I3. Titles outside the buffer are viable but not equal to the canon's a11y statement.**
- Titles are `GtkLabel`s with `AccessibleRole::Heading`, level 1, added through `add_overlay` (`titles.rs:35-44`). `A-TITLES` passes with 0 title characters in the buffer.
- Bible §6.4 says "the page is one text region exposed to Orca with paragraph, heading and list-like roles from the semantic model". Overlay headings are siblings of the text region. The reading order of the overlay against the chapter text is unverified.
- The heading role reading rests on one local run, not CI. The CI readback driver discards the probe record.
- The in-text `SectionMark` headings (scene or section titles) have no role in this design at all.
- Fix: the spec states the heading model explicitly and keeps Orca manual checks (owner check 1) on the title-to-text reading order. It also decides whether in-text section headings get any role.

**I4. Owner-side evidence is thinner than the verdict reads.**
- A-ORCA-MANUAL has no GNOME version, display server, IM or Orca version recorded. A-IME-MANUAL was never performed (IBus). The owner's later statement (DEVELOPMENT.md, 2026-12-22 checkpoint) is "tested locally", with no date or details. `A-CANON` was signed by an agent with no human.
- Fix: M6 MC-03 owner check 1 must record the session versions. Do not cite the spike Orca result as acceptance of the production editor. The DEVELOPMENT.md checkpoint already says this; the spec should repeat it.

**I5. Bible internal inconsistency on the empty chapter.**
- §6.4 "Empty chapter" row lists "Chapter head, `page.pad-top`, one empty line, `pad-bottom`". The "Top spacing" paragraph below it says the sheet starts with `page.pad-top` and the 4 em above of the head follows it.
- The spike geometry (`sheet_geometry.rs:63-79`) uses: pad-top, then 4 em, title, 2 em, first line, pad-bottom. The row's order reads the other way. A tester could reasonably expect either.
- Fix: ask the owner, or have the spec adopt the paragraph and rewrite the row to match.

**I6. Colour, font and token handling in the spike conflicts with the bible and repo rules.**
- `view.rs:58-64` hardcodes the Paper palette as Rust constants. `view.rs:380` and `titles.rs:12` embed hex literals in CSS strings. Bible §9 says page tokens live in one scoped stylesheet and a shared `PageTheme` struct, and that a CI check rejects colour literals in chrome CSS.
- Only Paper exists. Night, Light, Brighter and high contrast (§4.1, §4.5) are not represented. The sheet is drawn in Rust with no theme switch.
- Fix: put `PageTheme` (tokens and profile) in one module, read by the drawing code and the stylesheet. Do not copy `TOKENS`, which is a constant duplicate of §4.4 values.

**I7. Resource leaks and panics in the spike.**
- Every `ChapterSheetView` construction and every `TitleOverlays::attach` registers a new display-wide `CssProvider` that is never removed (`view.rs:113-121`, `titles.rs:23-31`).
- `.expect("fresh buffer has no such tag")` and `.expect("constant colour")` at `view.rs:106` and `:196`, plus `buffer.create_tag` invariants, are panics in a UI path. AGENTS §2.5 reserves panic for documented programmer invariants.
- Fix: one application-level stylesheet. Parse the colours once as constants, or from `PageTheme`.

**I8. Per-keystroke and per-frame cost, with one unmeasured factor.**
- `retag` runs on every buffer `changed`. It removes the gap tag over the whole buffer, then reapplies it at every chapter boundary (`view.rs:163-186`). That is O(chapters) per keystroke.
- `paint_desk_and_sheets` allocates a fresh `drawn` vector per snapshot and calls `iter_location` for the visible chapters.
- CI p95 is 7.3 ms (Xeon, Xvfb, release, no-vsync, 100 chapters, 150k words, spike mirror only, not the session). A local i7 run gave about 20 ms. The session's own recording p95 is about 62 us (M5 checkpoint, local, release).
- The sum has not been measured. Fix: re-measure typing latency on the production path (session + report apply + retag). Retag only the touched boundaries from `ChangeReport` ranges. Drop the per-snapshot `drawn` allocation unless a test needs it.

**I9. `visible_chapters` and extents lean on mark offsets, O(n) per call per frame.**
- `view.rs:322-329` walks `partition_point` over marks, calling `iter_at_mark(..).offset()` each time. That is fine at 100 chapters but is on the draw path and the title path. Cache the offsets per layout pass, not per call.

**I10. Large-book load stays on the main thread.**
- `A-LARGE` load is about 1.2 s (debug, Xvfb). The spike uses `set_text` of the full projection (`view.rs:221`). Add a decision for the spec: acceptable block, or progressive population. The NFR in the M6 plan should state a budget either way.

## Reusable versus spike-only (S1, experiment a)

| Piece | Verdict | Notes |
|---|---|---|
| `sheet_geometry.rs` (`Tokens`, `LineExtent`, `SheetRect`, `sheet_rect`, `pad_x`, 9 unit tests) | Reuse as a GTK-free module | Pure and tested. Replace the `TOKENS` constant with `PageTheme`. Keep the narrow-width rule (24 px under `width*zoom + 48`) and the zoom clamp 0.5 to 2.0. |
| `snapshot_layer(BelowText)` with `translate(visible.x, visible.y)` | Reuse the technique | The layer origin is buffer coordinates. Without the translate the sheets are misdrawn (verdict: needed for A-SCROLL). |
| Sheet rectangle from `iter_location` at the first and last line of a chapter | Reuse | `line_at_y` for finding the chapter under the top edge is required. `iter_at_location` fails in the margin. It also cut memory from over 2 GB to about 250 MB and latency by half. |
| Head space as `pixels-below-lines` tag on the previous chapter's last paragraph, plus top/bottom margins | Reuse, with patched retag | The tag carries the sum of one sheet's bottom reach and the next sheet's top reach. This is what makes an empty last chapter possible. |
| Titles as overlay labels, `y = first.top - head_below_em*em*zoom - natural_height` | Reuse the idea | Needs dynamic labels (C2), event-driven placement (C1), and the a11y re-check (I3). |
| Empty chapter rule (head space, pad-top, one empty line, pad-bottom) | Reuse | Holds without overlap per A-EMPTY-TRAILING. Resolve I5 first. |
| `paste_clipboard` override: delete the selection, then `parent_paste_clipboard` | Reuse | A stale iterator after a stopped `delete-range` put the pasted text in chapter 1. Add `EditSource::Paste` here. |
| `BoundaryGuard` handler structure (`applying` flag first, no `RefCell` borrow held across a buffer edit, per-chapter deletions in one user action) | Reuse the pattern, rewrite the body | See I1, I2. |
| `sync_column` margins from the sheet position | Reuse the computation | Not the tick (C1). |
| `fixture.rs`, `pixel_oracle.rs`, `latency_stats.rs`, `smoke.rs`, `checks/*`, `draw_offset` hook, `drawn` rect log | Spike-only | The pixel oracle and latency statistics are GTK-free and unit-tested. They could become a test helper if M6 adds a GTK check harness, but they are not a runtime dependency. |
| Zoom as CSS `font-size` (px) | Spike-only | It is a layout zoom. It does not follow the GNOME text scaling factor, and bible §8 requires testing at 200 % text scale. |
| Gelasio, Georgia, serif font stack | Spike-only | Bible §10 open point 1: Gelasio needs the SEC-02 licence check before bundling. |

Drop cap: not drawn, deferred to the paginated widget (bible §6.4 and §10 point 5, with a CANON GAP marker). M6 must not attempt it.

**`native-pagination`:** treat as spike-only for M6. Its 2026-12-07 finding is that paragraph padding tags are unfit for physical gutters. That does not contradict S1, which only uses them for vertical space between sheets. The page and Typst parts belong to the later paginated widget. Wayland, Orca and IME are not verified there (`RESULTS.md` status table). Do not import `surface.rs` (746 lines) or `ui.rs`.

## Integration points in the current tree

- `src/ui/editor_view.rs` is a single-chapter `GtkTextView` with native undo, an 800 ms autosave timer and `Library::save`. All of it is replaced. `Workspace.current: Option<OpenedBook>` must become the session handle, because the session now owns the book (`BookSlot::{Home,Away,Lost}`, moved to a flush worker).
- The save-failure UX in `editor_view.rs:119-130` (footer label "Not saved: {reason}" plus a Retry button) does not match bible §6.8, which requires an `AdwBanner` at the top of the content area, persistent until resolved, with "Show details". Replace it and the `Line::Status` smoke strings, and update the golden smoke diff.
- A banner needs details text. `StorageFailure`'s `Display` has no path and no manuscript text by design (OQ-M5-31). Decide what "Show details" shows, and where the retained session copy of a conflict is exposed (`KeepMine`/`ReloadAndReapply`, OQ-M5-26).
- GTK must poll the session. `EditingSession::poll()`, `next_flush_deadline()` and `flush_and_wait()` exist. There is no callback, so M6 must own a glib timer or idle that follows the deadline. The old code used `timeout_add_local_once`.
- Window composition: `window.rs` is not reviewed in depth. Bible §6.1 specifies `AdwOverlaySplitView`, BOOK and MARGIN panes, `AdwViewSwitcher` and F9/Shift+F9. grep finds no `Banner`, `OverlaySplit` or `ViewSwitcher` in `src/`, so none is built yet. The panes must mirror the caret per UX-17.
- Chapter-to-offset mapping for scroll-to-place and caret restore: `Place{chapter,range}` is in chapter scalars, so the registry (C2) must convert chapter plus scalar offset to buffer iter. Scalars versus GTK character offsets are both Unicode scalars, which matches (`Manuscript` offsets are scalar values).

## Tech debt that blocks or complicates M6

- The spike workflows are path-filtered to `spikes/**`. Changes under `crates/` do not trigger them, so the chapter-sheets spike can stop compiling against the M5 core without CI noticing. The spike still compiles against `Manuscript::new`, `parse_chapter`, `replace` and `project` by name, but I did not build it. If M6 lifts code, copy it into `src/ui/` and do not path-depend on the spike.
- Stale lint suppressions: `#![allow(dead_code)]` with "Not yet read by the session; a later M5 task wires it in" remains at `change_report.rs:9`, `grouping.rs:24` (`// Wired into the session by a later M5 task`), `history.rs:20` and `clock.rs:8`. The M5 checkpoint says these are wired. Remove them and let clippy show what is really dead. That includes `src/ui/window.rs:37`.
- `ChangeReport` is only a return value. OQ-M5-28 says forwarding it to every view is M6. M6 decides how the BOOK and MARGIN panes, the word count and the title overlays consume it (one signal object versus direct calls).
- M5 assumptions are still `[ASSUMED]` and affect M6: OQ-M5-24 (MC-03 tests are not `#[ignore]`), OQ-M5-26 (reload after `KeepMine`), OQ-M5-27 (an external chapter add while dirty), OQ-M5-29. Owner confirmation is pending.
- AGENTS §2.6 file complexity cap of 500: `spikes/chapter-sheets/src/checks/mod.rs` is 871 lines, `spikes/native-pagination/src/surface.rs` 746 and `spikes/publish-offline/src/main.rs` 783. This is spike code, but copying it would import the problem.

## Test coverage baseline

- Core: 872 library tests plus one doctest are counted (floor 873, M5 checkpoint, local). The change reports, the boundary decision and the structural commands are covered GTK-free. A GTK-free test for `apply_report` coordinate arithmetic does not exist yet, because the function does not exist yet.
- GTK: the repo has only the `--smoke` golden diff, `tests/keyboard_smoke.py` and the catalog gate. No test drives a production `TextView` for scroll, resize, zoom, boundary or latency. All of that exists only in the spike's `smoke.rs` and `checks/`, run in the spike's own workflow under Xvfb.
- The spike's coverage by criterion (A-SCROLL, A-RESIZE, A-ZOOM, A-BOUNDARY, A-EMPTY-TRAILING, A-LARGE, A-LARGE-LATENCY, A-TITLES, A-IME-AUTO, A-ORCA-ATSPI) was observed passing three times in CI on eba5c14 (PR #14). It was never run against the session, Undo, structure changes, banners or the panes.
- Not covered anywhere: IBus composition, Orca on the production editor, Wayland, 200 % text scale, high contrast, Night and Light profiles, cross-chapter selection with a large gap, selection highlight in the head space.

## What was done well

- The spike stayed honest. The verdict records the attempt budget, the failures that forced `view.rs` changes, the limits of the automated runs and the manual items not performed. The lint tooling (`m3-common`) enforces it.
- `sheet_geometry.rs` is pure, documented with its reading of the tokens, and covered by tests for zoom steps, the exact 728 px threshold and empty-chapter non-overlap.
- `boundary_guard.rs` documents its re-entrancy design, never holds a borrow across a buffer edit, and treats a deleted mark defensively. It is the right shape to rebuild on.

## Verdict: APPROVE WITH NOTES

The spikes support starting M6 on `GtkTextView`. The notes are findings C1 to C3 to design away in the spec, plus the owner questions in I5 and I4.

## Spec Inputs

**Components and files affected**
- Replace `src/ui/editor_view.rs` (autosave, `Library::save`, footer status and Retry). Adapt `src/ui/window.rs` (session in place of `OpenedBook`; BOOK/MARGIN panes, header, `AdwBanner`). `src/ui/smoke/*`, `tests/golden/smoke-en.txt` and catalogs (`po/`) follow the string changes.
- New GTK modules (suggested, one responsibility each): a chapter-sheet view (below-text layer, margins), a chapter registry keyed by `Uuid`, title overlays, an edit bridge (GTK signals to `EditingSession`), `apply_report`, a banner and failure presenter, and a `PageTheme` module.
- Lift into the app, not as a path dependency on the spike: `sheet_geometry.rs` and its tests.
- Core: no change is needed for rendering. `ChangeReport` and `HistoryStep` may need a way to get the replacement text without re-reading the manuscript, to be decided.
- Docs: bible §6.4 empty-chapter row (I5), §6.8 refused-merge pattern, `DEVELOPMENT.md` M6 checkpoint.

**Patterns to follow**
- The `applying` flag checked first, no borrow held across a buffer mutation, user-action grouping for multi-piece edits.
- Left-gravity marks per chapter, located by `Uuid`. `line_at_y` for the visible chapter. `iter_location` for line extents. The `paste_clipboard` override.
- Event-driven layout, a single application stylesheet, `PageTheme` shared with the drawing code.
- AGENTS §2.4: keep guard scope visible; GTK objects stay on the main thread; the session is the only owner of the book.

**Anti-patterns**
- Tick callbacks that never stop (C1). Index-keyed parallel vectors (C2). A private `Manuscript` mirror (I1). `CssProvider` per instance, hex literals in Rust and CSS (I6, I7). `expect` on UI paths. Copying spike checks or fixtures into the product.
- Do not try drop cap, typewriter scrolling or focus mode in M6 unless the plan lists them.

**Integration constraints**
- Main-thread session handle, so GTK needs a timer that follows `next_flush_deadline` and a close path that calls `flush_and_wait` (a blocking call, so decide where it may run).
- Edits arrive inside buffer signal handlers, so structural commands (boundary join, delete chapter) must run after the emission.
- Save-failure state comes from `flush_state()` and `SessionError`; `StorageFailure::Display` carries no path (OQ-M5-31).
- Bible: sheet geometry §4.4, empty chapter and top spacing §6.4, banner §6.8, panes and F9 §6.1/§6.3, accessibility §8 (200 % text scale, high contrast, Orca).

**Blocking tech debt**
- Stale `#![allow(dead_code)]` in the session modules, no GTK-free `apply_report`, no production GTK test harness, unconfirmed M5 assumptions (OQ-M5-24/26/27/29), and the spike CI not covering core changes.

**Test coverage baseline**
- Core 873 counted tests (local, M5 checkpoint). GTK: golden smoke, keyboard smoke and catalog checks only. Spike criteria A-SCROLL through A-ORCA-ATSPI passed in CI on eba5c14 against the spike's mirror, not the session. IBus, production Orca, Wayland, 200 % scale, Night/Light/high contrast: no evidence. MC-03 owner check 1 stays open and needs recorded versions.

**Lessons for the caller to persist (I cannot write memory):**
- When reviewing a GTK spike for reuse, grep for `add_tick_callback` before trusting its a11y verdict, because a permanent tick keeps the frame clock busy and may hide the widget from AT-SPI.
- When a spike carries a parallel index-keyed list per concern (marks, labels, guard copy), assess whether structural edits can re-sync it; static fixtures hide the problem.
- Spike workflows filtered to `spikes/**` do not run on core changes, so a lifted spike can bit-rot.