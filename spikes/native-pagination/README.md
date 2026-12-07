# Native pagination spike (SP-01 / SP-05)

Isolated feasibility experiment, not the application bootstrap. No WebView. One native GtkTextBuffer, Pango measurement, a pure Rust paragraph paginator and a Typst CLI export. The editor uses default Adwaita styles and an ordinary native header bar.

## Run the recommended experiment

    cargo run --release -- --surface
    cargo run --release -- --surface-large

The first command opens the small editable facing-page fixture; the second opens the synthetic 150k-word corpus in the integrated bounded viewport. The latter passed the integrated CI viewport smoke but remains experimental. See [RESULTS.md](RESULTS.md) and [VALIDATION.md](VALIDATION.md). Both discard changes on exit.

For functional testing on a memory-constrained machine, use `CARGO_PROFILE_DEV_DEBUG=0 cargo run -j 1 -- --surface` instead of a release build. Do not compare debug timings against the CI release benchmark. The owner's six local checks passed with the earlier candidate; see RESULTS.md.

## Run the original paragraph-tag experiment (historical)

Rust stable, GTK >= 4.8, libadwaita (1.5 recommended), pkg-config. Ubuntu 24.04: libgtk-4-dev libadwaita-1-dev pkg-config; Fedora: gtk4-devel libadwaita-devel pkgconf-pkg-config. Install Typst separately for PDF export.

From this directory:

    cargo run
    cargo run -- --large
    cargo run -- --file /path/to/plain-prose.md

Ctrl+Shift+P switches between continuous and paginated editing, also available via the Pages button. Ctrl+Z and Ctrl+Shift+Z use native GTK undo/redo. Shift+arrow selects across page breaks. Edits are in memory only: closing discards them. Do not use a real manuscript for writing; the original input file is never overwritten.

## Test

    cargo test --no-default-features
    cargo test
    xvfb-run -a cargo run -- --smoke

The GTK smoke verifies content, selection, cursor, paragraph cache and text undo/redo after adding/removing layout tags. It is not a GUI input, IME or accessibility test.

    cargo run --no-default-features -- --export fixtures/manuscript.md manuscript.pdf

Requires Typst CLI; the existing destination will never be overwritten. Template uses the manuscript as data, not executable Typst. Input is plain prose, not a CommonMark parser.

## Original paragraph-tag experiment: validation scope

- Page breaks use paragraph padding tags; never insert text.
- A noninteractive drawing overlay marks the approximate page gutters.
- Reflow occurs after a 120 ms debounce; measured paragraph heights are cached by content and width. It still scans all paragraphs and reapplies all layout tags. It is not the final incremental stable-suffix algorithm.
- The status line reports estimated pages, oversized paragraphs, uncached measurements and synchronous reflow time. It does not measure rendered frame latency.
- The deterministic synthetic 150k-word corpus is for early performance exploration, not a representative benchmark.

Known limits: oversized paragraphs are reported, not split; page geometry is approximate because Pango measurements may differ from GtkTextView's internal layout. The trailing empty paragraph cannot receive a tag. Tags may be stale during debounce. No editable facing pages, chapter-file model, Markdown formatting, drop caps, footnotes, page headers, screenplay, preview or Flatpak. Font changes other than width are not handled by cache invalidation.

## Historical remaining experiments

Test physical page geometry and keyboard selection on a realized widget, long paragraphs, typing latency and reflow at the start/middle/end of a realistic long manuscript; evaluate line-level pagination and stable suffix reflow. Verify IME, Orca and keyboard focus on GNOME Wayland, facing pages, and Typst preview/export consistency. Record hardware and results before closing SP-01/SP-05. No automatic release or production merge.

## Experimental results

See [RESULTS.md](RESULTS.md). Run the optional native measurement benchmark with `cargo run --release -- --benchmark`. The standalone Pango probe is a diagnostic only, not a production dependency or a substitute for Rust/GTK tests.

## Second experiment: actual geometry and line-level layout

    cargo run -- --geometry
    cargo run -- --line-probe

The first command realizes a GtkTextView and tests whether paragraph padding tags can create exactly one gap at an arbitrary wrapped line without changing the manuscript. A reported false is a negative feasibility result, not a failed diagnostic. The second shapes text with Pango, packs visual lines into page bodies, preserves exact UTF-8 source coverage and calculates facing-page positions. It is layout-only: no new editable surface, cursor hit-test or accessibility implementation yet. Pango >= 1.50 is required for line indices. Both run in CI under Xvfb.

For local GNOME tests, use [VALIDATION.md](VALIDATION.md). The first editor remains a paragraph-tag experiment, not the intended production surface.

## Third experiment: editable facing-page drawing surface

    cargo run --release -- --surface
    cargo run -- --surface-smoke

A small synthetic fixture in a single native GtkTextBuffer. Pango shapes visual lines, Rust assigns them to pages, and a GTK DrawingArea draws both facing pages using PangoCairo. Switch to a native continuous GtkTextView with Ctrl+Shift+P; both share the same selection, caret and undo history. Click a line, type, select with Shift+arrows, Ctrl+A/C/X/V, Ctrl+Z/Shift+Z. The smoke exercises a realized surface, Pango hit-test, cross-page buffer selection, IM commit signal and native undo/redo. It is not a full keyboard, IME or screen-reader E2E test.

Known limits: complete document reshaped after every mutation, small fixture only; no preedit, surrounding-text exchange, Orca accessible text interface, full bidirectional visual cursor affinity, drag selection, preferred x across repeated vertical moves, rich text or single-page custom mode. No claim of production suitability. The preview and publication engine remain Typst, not this surface.

### Actual keyboard E2E (X11 only)

    cargo build
    xvfb-run -a dbus-run-session -- python3 tools/keyboard_smoke.py

Requires xdotool; test-only --surface-e2e mode writes length-prefixed captures to a new temporary file and exposes capture/quit accelerators. It never writes a manuscript. The script sends actual X11 key events, tests full cross-page selection, clipboard cut/paste, switch of editing surface with active selection, typing and native Undo/Redo. It is not a Wayland, IME preedit or accessibility test.

## Line-level incremental benchmark

    cargo run --release -- --line-benchmark

Pango shapes logical LF-separated paragraphs into visual lines, caches line metadata by paragraph text, and Rust reuses the unchanged prefix and stable suffix of the page plan. It compares all line placements and reconstructed UTF-8 bytes with a fresh full layout for edits at the start, middle and end of a synthetic 150k-word manuscript. Cache invalidation for font/width in the interactive widget is not implemented here. This reference algorithm scans metadata and clones placements; it excludes glyph rendering, viewport virtualization, memory and end-to-end frame latency. The subsequent integrated candidate connects an equivalent shaped-paragraph cache and this plan to the visible surface; see the next section.

## Integrated long-document surface

    cargo run --release -- --surface-large
    cargo run --release -- --surface-large-smoke

The editable candidate now retains immutable shaped paragraphs, reuses line placements with the stable-suffix reference algorithm, and draws only the viewport-sized native GTK surface using adjustments and GTK scrollbars. It builds a UTF-8 character index and locates visible page ranges with binary searches. The smoke uses the same visible surface and actual GtkTextBuffer edits at beginning, middle and end of the synthetic 150k-word corpus; asserts exact source coverage and bounded painted lines. Reported mutation time is synchronous buffer/reflow time, not key-to-photon latency. Cache keys are paragraph text and current Pango context serial for this fixed geometry. This is still a full metadata scan and retained paragraph layouts; memory, real fonts/styles/geometry invalidation and Wayland interaction must be measured, and IME preedit/Orca remain unimplemented.
