# Verdict: experiment a

<!-- Instantiated with: python3 -I spikes/m3-common/verdict_lint.py --init a. Lint: verdict_lint.py VERDICT.md --experiment a [--final] -->

| Field | Value |
|---|---|
| Date | 2026-12-21 |
| Experiment | a |
| Parent criteria | Parent plan 6.1 phase 3(a), MC-01: sheets on one GtkTextView, one per chapter |
| Commit | eba5c14ec4f5b0cbf259bf55f44fc639c84d6bcd (PR #14 head; the pull_request runs check out its merge ref, so records carry that SHA) |
| GTK / Libadwaita | GTK 4.22.4, libadwaita 1.9.1 (CI records); crates gtk4 0.11, libadwaita 0.9 |
| Other versions | rustc 1.100.1 (20ddd0171 2026-11-25); Python 3 for the lint; Typst, checker and dictionary: not applicable to experiment a |
| Backend and renderer | X11 on Xvfb (GitHub Actions), GDK_DEBUG=no-vsync except for the AT-SPI readback, cairo renderer forced by the checks; no Wayland; AT-SPI session bus for the readback |
| Build profile | debug for --smoke, --check and cargo test; release for --latency (the mode refuses a debug build) |
| Time box | Attempt budget: two drawing strategies, S1 below-text layer plus head-space tag plus title overlays, S2 the same with draw-only titles (T2); full suite once per fix attempt, at most 3 fix attempts per strategy (spec 4.3.4). Used: S1 suite run 1 (8 of 10 automated Must criteria failed), then 3 fix attempts on S1 with the suite rerun after each; S2 not built, because S1 passes every automated Must criterion that this host can run |
| Stop rule | Any Must criterion still failing after S1 and S2; or a pass needs a change under src/ or crates/, GTK private API or unsafe. Outcome FAIL then needs the ADR and the plan section 8 line (FR-13) |
| Stop rule hit | no |
| Outcome | PASS |

| Criterion | FR | Kind | Result | Evidence | Notes |
|---|---|---|---|---|---|
| A-BUILD | FR-01 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: build, domain tests, format and clippy -D warnings steps passed | Locked build in its own workspace against gtk4 0.11 and libadwaita 0.9 |
| A-SCROLL | FR-02 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-SCROLL pass in run1 to run3.jsonl, max_misalignment_px 0, max_edge_jump_px 0, 5 chapters sampled | 100 chapters, 150,000 words. Passing needed the view.rs changes listed under Decision |
| A-RESIZE | FR-03 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-RESIZE pass at 1200, 800 and 500 px in all three runs, misalignment 0 px, pad_x 72 / 72 / 24 px | Narrow rule applies at 500 px |
| A-ZOOM | FR-04 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-ZOOM pass at 50, 75, 100, 125, 150 and 200 percent in all three runs, largest misalignment 0.5 px | Limit is 1 px |
| A-BOUNDARY | FR-05 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-BOUNDARY pass in all three runs, chapters_checked 100, buffer_equals_projection true | Includes paste with a newline across a boundary and edits the core must reject. Passing needed the paste_clipboard override |
| A-EMPTY-TRAILING | FR-06 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-EMPTY-TRAILING pass in all three runs, letters_typed 2, sheet_covers_new_line true | The desk below the last sheet is not measured by this check |
| A-LARGE | FR-07 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-LARGE pass in all three runs, 150,000 words, 100 chapters, load about 1.2 s | Debug build, Xvfb |
| A-LARGE-LATENCY | FR-07 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-LARGE-LATENCY pass, release build, p95 7.251 / 7.298 / 7.196 ms, p50 about 5.4 ms, 1500 samples per run | Threshold p95 below 50 ms. Intel Xeon 6975P-C, 4 logical CPUs, Xvfb with no-vsync: not Wayland evidence. An earlier local run on an i7-11850H gave p95 about 20 ms |
| A-TITLES | FR-08 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-TITLES pass in all three runs, title_chars_in_buffer 0, headings 100, titles_match true | Titles are overlays; the buffer holds no title character |
| A-IME-AUTO | FR-09 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: A-IME-AUTO pass in all three runs, preedit_seen, committed_once, separator_kept and chapters_unchanged true | gtk-im-context-simple scripted by xdotool: not IBus evidence |
| A-IME-MANUAL | FR-09 | not tested | not tested | - | Path: run "stesura-chapter-sheets-spike --manual" in a real GNOME 50 Wayland session with IBus and a composing engine (for example ibus-typing-booster), compose into the sheet view across a chapter boundary. Reason: no such session was available to this run (Xvfb only, no IBus, no Wayland); no person performed it |
| A-ORCA-ATSPI | FR-10 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423184, artifact chapter-sheets-evidence: atspi_readback.py 26 of 26 caret and length steps ok in each of three runs; title headings: local: bash -c 'target/release/stesura-chapter-sheets-spike --a11y-probe < <(yes next)' on an AT-SPI bus at eba5c14, record A-ORCA-ATSPI pass, titles_heading_with_name 3 of 3 (not CI-verified) | Automated AT-SPI, Xvfb, no Orca. The CI driver reports caret and length only and discards the probe record and exit status, so the heading roles rest on the local run; the local bus used GNOME 50 SDK registry and bindings |
| A-ORCA-MANUAL | FR-10 | not tested | not tested | - | Path: start "stesura-chapter-sheets-spike --manual" in a real GNOME 50 Wayland session, turn Orca on and walk caret, line and chapter title (heading) reading across two chapters. Reason: no Orca session was available to this run and no person performed it; the manual part is outstanding |
| A-CANON | FR-11 | manual | pass | performer: gnome-app-developer (agent, no human); date: 2026-12-21; session: desk review of spec 6.1 canon-gap notes and spikes/chapter-sheets/src/sheet_geometry.rs plus the A-EMPTY-TRAILING and A-TITLES runs above, no GNOME session | Recorded, not resolved by the owner. CANON GAP 1, empty chapter (bible 6.4 has no state): decision, keep the experiment geometry (head space, page.pad-top, one empty line, page.pad-bottom), which A-EMPTY-TRAILING shows holds without overlap; ask the owner to add an Empty chapter state to 6.4; no canon anchor invented. CANON GAP 2, type.dropcap.lines (3 lines): decision, no drop cap in the continuous GtkTextView view (text cannot flow around a multi-line glyph box); it stays a paginated and PDF concern, and an editor drop cap would need custom drawing, which belongs to the custom-widget fallback. CANON GAP 3, page.pad-top against type.chapter-head: decision, order is pad-top, then 4 em head above, title, 2 em below, then pad-bottom, as sheet_geometry.rs implements; owner to confirm in 4.3 and 4.4 |

Evidence: automated = CI run URL + artifact + criterion line, or "local: <command>" (not CI-verified);
manual = "performer: <name>; date: YYYY-MM-DD; session: <GNOME version, Wayland or X11, IM engine, Orca version>".

## Decision

MC-01: pass. Strategy S1 (below-text layer, head-space tag, title overlays) passes every automated Must criterion in CI, three runs each, and the AT-SPI readback passes. The manual rows A-IME-MANUAL and A-ORCA-MANUAL are outstanding under the allowance in spec 5.2.3: no IBus composition or Orca session on GNOME Wayland has been performed. The custom-widget fallback is not needed on this evidence.

Changes that passing needed in view.rs: the below-text layer is translated back from buffer to window coordinates; visible chapters are found with line_at_y instead of iter_at_location (which also cut memory from over 2 GB to about 250 MB and latency by half); paste_clipboard deletes a cross-chapter selection itself before pasting.

Changes made while getting CI green: the fixture builds the core Manuscript through markdown::parse_chapter (M4 removed ChapterText); the a11y probe sets its program name; the readback runs without GDK_DEBUG=no-vsync.

Limits: Xvfb with a cairo renderer, a synthetic 100-chapter fixture, no Orca, no IBus, no Wayland.

## Consequences

No ADR and no plan section 8 line: the outcome is not FAIL (FR-13).

For the continuous editor (Milestone 6): GTK registers with AT-SPI from an idle callback, so a view that keeps the frame clock permanently busy may never appear to screen readers. This was observed only with GDK_DEBUG=no-vsync on Xvfb; check that the sheet drawing does not redraw continuously.

## History (not evidence)

2026-12-07: an earlier exploratory run (native-pagination spike, parent validation log) found paragraph-padding tags unfit for physical gutters and recommended a dedicated widget. It was a different spike and set of checks and is not cited in the Evidence column.
