# Native pagination spike (SP-01 / SP-05)

Isolated feasibility experiment, not the application bootstrap. No WebView. One native GtkTextBuffer, Pango measurement, a pure Rust paragraph paginator and a Typst CLI export. The editor uses default Adwaita styles and an ordinary native header bar.

## Run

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

## Validation scope

- Page breaks use paragraph padding tags; never insert text.
- A noninteractive drawing overlay marks the approximate page gutters.
- Reflow occurs after a 120 ms debounce; measured paragraph heights are cached by content and width. It still scans all paragraphs and reapplies all layout tags. It is not the final incremental stable-suffix algorithm.
- The status line reports estimated pages, oversized paragraphs, uncached measurements and synchronous reflow time. It does not measure rendered frame latency.
- The deterministic synthetic 150k-word corpus is for early performance exploration, not a representative benchmark.

Known limits: oversized paragraphs are reported, not split; page geometry is approximate because Pango measurements may differ from GtkTextView's internal layout. The trailing empty paragraph cannot receive a tag. Tags may be stale during debounce. No editable facing pages, chapter-file model, Markdown formatting, drop caps, footnotes, page headers, screenplay, preview or Flatpak. Font changes other than width are not handled by cache invalidation.

## Remaining experiments

Test physical page geometry and keyboard selection on a realized widget, long paragraphs, typing latency and reflow at the start/middle/end of a realistic long manuscript; evaluate line-level pagination and stable suffix reflow. Verify IME, Orca and keyboard focus on GNOME Wayland, facing pages, and Typst preview/export consistency. Record hardware and results before closing SP-01/SP-05. No automatic release or production merge.

## Experimental results

See [RESULTS.md](RESULTS.md). Run the optional native measurement benchmark with `cargo run --release -- --benchmark`. The standalone Pango probe is a diagnostic only, not a production dependency or a substitute for Rust/GTK tests.
