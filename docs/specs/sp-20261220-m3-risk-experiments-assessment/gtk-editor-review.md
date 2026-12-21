I could not save the report to `/home/stesura-dev/stesura/docs/specs/sp-20261220-m3-risk-experiments-assessment/gtk-editor-review.md`. This agent has no write grant, so the caller needs to persist the content below. The directory exists and is empty.

I did a static read only and ran no build, test or smoke. **[V]** means read in source or docs. **[I]** means inference to confirm. The 2026-12-17 GTK assessment cites old line numbers (`ui.rs` was 631 lines, it is now 658), so the lines below are re-verified.

# [M3-ASSESS] GTK editor and `manuscript.rs` for the chapter-sheet spike (3a)

## Summary
`ui.rs` is still a monolith, and its single-chapter `GtkTextView` is not a base for sheets. That is acceptable for 3a, because the spike must not touch it. The cleanest route is a new isolated spike crate that depends on `stesura-core`, follows the `spikes/native-pagination` smoke pattern, and brings its own acceptance harness. The pagination spike's CI cannot validate the GNOME 50 GTK floor that the app and the (c) accessibility result target.

## Findings

### Critical (would make the experiment invalid or misleading)
1. **The spike cannot test the target GTK floor if it copies the pagination spike's build setup.**
   - `spikes/native-pagination/Cargo.toml` pins gtk4 0.9 with `v4_8`, adw 0.7 and pango 0.20.
   - The app uses gtk4 0.11 with `v4_22` and adw 0.9 with `v1_9` (`Cargo.toml:27-28`).
   - `native-pagination-spike.yml:28` installs distro `libgtk-4-dev`, and the job runs `cargo +stable`.
   - A 3a/3c verdict from that setup says nothing about the GNOME 50 runtime. The `AccessibleText` subclass API only exists in gtk4 0.11.5 (`subclass/accessible_text.rs`).
   - Fix: the new spike must use `gtk4 0.11` with `v4_22`, and run in the dev container or the GNOME 50 SDK. The verdict must state the exact GTK version it was measured on.
2. **GTK-level behaviour cannot be proven under Xvfb.**
   - Orca, IME preedit and real Wayland input are outside what Xvfb can establish (AGENTS.md §5, last paragraph).
   - The `--smoke` pattern fits scroll, resize, zoom, boundary edits, the empty/trailing chapter and the 150k fixture.
   - The IME preedit and Orca criteria need a recorded manual run on GNOME Wayland. The verdict must label each criterion "automated" or "manual", with the owner's date.
   - Do not write "pass" for a criterion that was only exercised by `emit_by_name("commit")`. The pagination surface smoke does exactly that at `surface.rs:674`, and it sets `im.set_use_preedit(false)` at `surface.rs:233`.

### Important
3. **`ui.rs` is still one 658-line file.**
   - It holds localisation, `Workspace` (~15 fields), a ~200-line `build_window` (`ui.rs:291-488`), app start and both smoke suites (`ui.rs:528-656`).
   - The `ui.rs` split from the earlier assessment's "tech debt first" list has not happened. Only `error_text` and three smoke modules exist under `src/ui/`.
   - 3a does not need it, because the spike is independent. But M6 will have to extract the editor from `build_window`. Do not hang spike code off `Workspace`.
4. **The spike must not be added to the app crate.**
   - `--smoke` runs inside the Flatpak (`flatpak.yml:37`) and the application workflow.
   - A multi-chapter fixture in `ui::smoke` would couple an experiment to the release gate.
   - Fix: add `spikes/chapter-sheets/` with its own `Cargo.toml`. The root `Cargo.toml:4` already excludes spikes with `exclude = ["spikes/native-pagination"]`, so add the new path to that list.
   - Give it its own path-filtered workflow modelled on `native-pagination-spike.yml`. The `application.yml` path filter (`src/`, `tests/` …) will not trigger for it, so a CI "not run" is not green.
5. **Reuse `Manuscript` and `Projection` instead of re-inventing offsets.**
   - Relevant API:
     - `Manuscript::new`, `project()` returning `Projection { text, spans }`
     - `position`/`offset` (`manuscript.rs:43-72`)
     - `replace` (`:147-178`)
   - `replace` already keeps separators and empties middle chapters. It is labelled "a safe interim policy, not final structural merge behavior".
   - `stesura-core` is GTK-free, so the spike can depend on it by path. Do not copy the offset math.
   - Source order for the buffer: the `\n` between chapters is virtual, and the spike buffer should be exactly `Projection.text`. That makes the "titles outside buffer" criterion testable by asserting that buffer text equals the projection and that no title text appears in it.
6. **Cross-chapter delete is the real GtkTextView risk and the current code does not handle it.**
   - A native delete over the virtual `\n` makes `projected_action.rs:137-145` reject the action. Nothing restores the buffer (smoke `projected_group_smoke.rs:80-98`, per the earlier assessment).
   - The spike should include "select across a boundary, then Delete / Backspace / cut / paste / type-over / drag" as pass/fail. Use real key-binding signals (`delete-from-cursor`, `cut-clipboard`, `paste-clipboard`), not direct buffer calls.
   - The verdict should say whether GTK allows pre-mutation interception (`TextBuffer` `insert-text`/`delete-range` before-default handlers, or a `TextView` subclass) or only after-the-fact repair. This answers the 3a fork between sheets-on-GtkTextView and the custom widget.
7. **The tag-based sheet approach has known documented limits from the pagination spike.**
   - The spike README says a trailing empty paragraph cannot receive a tag.
   - It also says tags go stale during the debounce, and that Pango measurement may differ from GtkTextView's internal layout.
   - The experiment must cover these. An empty last chapter and an empty first chapter are explicit fixtures in the brief. They are exactly where tag-based spacing breaks.
   - Include an "edit at the first and last character of a chapter" matrix, because inserting at a tag boundary inherits or loses the tag.
8. **Reuse the pagination spike's measurement code instead of rewriting it.**
   - The pagination spike already holds the 150k-word synthetic corpus, a benchmark and viewport smokes, with `sample.rs` and `fixtures/manuscript.md`.
   - Reuse them and cite RESULTS.md numbers for comparison. Record hardware and build flags (AGENTS.md §2.7).
   - Release versus debug timings must not be compared (README note).

### Suggestion
9. **Per-keystroke domain cost matters for the verdict.**
   - `commit_projected_group` writes synchronously (`editing_session.rs:158-189`) and re-verifies all chapters.
   - 3a should record edit latency with the buffer and tags only. Keep persistence out of the loop, so the verdict isolates the widget.
   - Note this explicitly. Otherwise a slow result gets mis-attributed to GtkTextView.
10. **`install_style` (`ui.rs:272-283`) sets one rule: `textview.manuscript { font-family: serif; font-size: 18px; }`.**
    - Sheet width and padding should come from CSS or tag properties. The canon asks for page tokens (Gelasio 17 px, 72/70/90 px padding).
    - Use those values in the spike so zoom results are representative. Zoom is a pass criterion, so test font-scale changes and a text-scale factor, not only window resize.
11. **The current editor layout cannot show a desk.**
    - `ScrolledWindow` is nested in an `adw::Clamp` (`ui.rs:353-362`).
    - The sheet and desk must be drawn inside the scroller. Either subclass `TextView` and draw behind the text, or use `GtkTextView` border windows and `gutter` children.
    - Test both approaches only if time allows; the time box is 1 day.

## What was done well
- `projected_action.rs` is a clean read-only adapter: it never vetoes or rewrites the buffer, which is a good boundary for the experiment to probe.
- The `--smoke` harness runs real GTK objects and exact UTF-8 round trips (`ui.rs:528-566`), and the recovery smoke uses the real journal wire format. That is a good model for deterministic spike checks.
- `manuscript.rs` has Rustdoc with `# Errors` and tests (7 `mod tests`/`#[test]` hits), and its offsets are in Unicode scalar values, which suits Italian text and emoji fixtures.

## Verdict
**APPROVE WITH NOTES** for a spike-only approach. No production code needs to change before 3a. Item 1 must be resolved in the spike's `Cargo.toml` and CI. Items 2 and 6 define what "pass" means.

## Spec Inputs

### Components and files affected
- **New**: `spikes/chapter-sheets/` (Cargo project with a GTK-free module for fixtures and offset checks).
- **Edit**: root `Cargo.toml:4` (`exclude` list).
- **New CI file**: a workflow modelled on `.github/workflows/native-pagination-spike.yml`.
- **Docs**: a spike `RESULTS.md` with the pass/fail verdict, and `DEVELOPMENT.md` checkpoint (AGENTS.md §4).
- **Read-only dependencies**:
  - `crates/stesura-core/src/manuscript.rs` (`Manuscript`, `Projection`, `Span`, `Position`, `replace`)
  - `src/ui/projected_action.rs`
  - `src/ui/projected_group_smoke.rs`
- **Reference-only, not modified**: `spikes/native-pagination/` (`sample.rs`, the 150k corpus, `surface.rs`, `tools/keyboard_smoke.py`).
- **Not touched**: `src/ui.rs`, `src/main.rs`, `Workspace`, and the app `--smoke` run.

### Patterns to follow
- Own `--smoke` flag plus named experiment flags, as in `spikes/native-pagination/src/main.rs:49-65`.
- One GTK-free library target (feature-gated `gui`) so fixtures and the offset policy run with `cargo test --no-default-features`.
- Weak references in signal closures. Synthetic deterministic fixtures with Unicode (Italian accents, `«»`, emoji such as 🌱).
- A written verdict per criterion with a status column: automated, manual, or not tested.

### Anti-patterns
- Do not add spike code to `Workspace`, `build_window` or `ui::smoke`.
- Do not insert chapter titles into the buffer.
- Do not claim IME or Orca pass from signal emission or from Xvfb.
- Do not copy `Manuscript` offset logic into the spike.
- Do not mix persistence latency into the widget measurement.
- Do not compare debug and release timings.

### Integration constraints
- GTK floor: gtk4 0.11 with `v4_22`, adw 0.9 with `v1_9`. The spike toolchain and CI image must match the GNOME 50 runtime, not distro `libgtk-4-dev` with gtk4 0.9.
- `stesura-core` stays GTK-free (`--no-default-features` builds).
- The virtual chapter separator cannot be removed by edits (`manuscript.rs` doc). Offsets are scalar values, not bytes or UTF-16.
- The Flatpak and `application.yml` gates must remain unaffected, and the spike workflow must be path-filtered.
- The 3a verdict feeds M6 via plan §8 (fail → custom-widget fallback, pulling 3c forward).

### Tech debt that blocks the feature
- None blocks a spike.
- Worth resolving before M6: `ui.rs` split (editor extraction from the ~200-line `build_window`), `EditingSession` per-commit synchronous persistence, and the lack of a pre-mutation edit-interception design for cross-chapter delete.

### Test coverage baseline
- `manuscript.rs`: unit tests (GTK-free).
- GTK UI: no `#[test]`. Coverage is `--smoke` only (create, insert, save, reopen, recovery, projected adapter, failure smoke).
- Untested: real key-path edits, IME preedit, accessibility (no a11y bus in CI), scroll/zoom/resize, large-document latency in the app.
- Pagination spike has the closest prior evidence: realised-widget smokes, a keyboard smoke via Python, and a 150k-word viewport smoke. It is commit-only for IME and has no accessible-text implementation.

## Memory lessons (proposed, for the caller to persist)
- When asked to assess a spike on a GTK floor, compare the spike's gtk4/adw crate versions and CI image with the app's before accepting any verdict, because the pagination spike pins gtk4 0.9 / GTK 4.8 while the app is 0.11 / 4.22.
- When a workflow asks code-reviewer to write a report file, return the content inline and state it was not written (this role has no write grant). This recurred.

Files read: `/home/stesura-dev/stesura/src/ui.rs`, `/home/stesura-dev/stesura/src/main.rs`, `/home/stesura-dev/stesura/crates/stesura-core/src/manuscript.rs`, `/home/stesura-dev/stesura/spikes/native-pagination/README.md`, `/home/stesura-dev/stesura/docs/specs/lp-20261217-stesura-1-0-assessment/gtk-ui-assessment.md`, `/home/stesura-dev/stesura/.github/workflows/native-pagination-spike.yml`.